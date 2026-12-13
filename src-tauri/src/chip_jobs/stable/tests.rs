//! Pass comparison, pass-count validation, and admission by support tier.

use minipro_core::device::ProgrammerModel;

use super::{PassOutcome, REPORTED_RUNS, compare_passes, validate};
use crate::jobs::MemoryRegion;
use crate::{
    buffers::compare::Run,
    chip_jobs::{admit, validate_request},
    jobs::{ConnectionMethod, JobOperation, JobRejection, JobRequest},
    model_profile::ModelProfile,
};

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|address| (address % 251) as u8).collect()
}

fn altered(at: &[usize]) -> Vec<u8> {
    let mut bytes = pattern(4096 * 3);
    for &address in at {
        bytes[address] ^= 0x01;
    }
    bytes
}

#[test]
fn identical_passes_return_the_first_pass() {
    let mut reads = 0;
    let outcome = compare_passes(3, |_| {
        reads += 1;
        Ok::<_, ()>(pattern(4096 * 3))
    })
    .unwrap();
    assert_eq!(outcome, PassOutcome::Stable(pattern(4096 * 3)));
    assert_eq!(reads, 3);
}

#[test]
fn differing_passes_report_the_union_of_their_runs() {
    let outcome = compare_passes(4, |pass| {
        Ok::<_, ()>(match pass {
            2 => altered(&[0x10, 0x11, 0x2000]),
            4 => altered(&[0x12, 4096 * 3 - 1]),
            _ => pattern(4096 * 3),
        })
    })
    .unwrap();
    let PassOutcome::Unstable(report) = outcome else {
        panic!("expected an unstable read");
    };
    assert_eq!(report.passes, 4);
    assert_eq!(report.differing_passes, [2, 4]);
    assert_eq!(report.differing_bytes, 5);
    assert_eq!(report.run_count, 3);
    assert_eq!(
        report.runs,
        [
            Run::new(0x10, 0x13),
            Run::new(0x2000, 0x2001),
            Run::new(0x2fff, 0x3000)
        ]
    );
    assert_eq!(report.last_address, Some(0x2fff));
}

#[test]
fn a_shorter_pass_differs_past_its_end() {
    let outcome = compare_passes(2, |pass| {
        Ok::<_, ()>(pattern(if pass == 1 { 100 } else { 96 }))
    })
    .unwrap();
    let PassOutcome::Unstable(report) = outcome else {
        panic!("expected an unstable read");
    };
    assert_eq!(report.runs, [Run::new(96, 100)]);
}

#[test]
fn reported_runs_are_bounded_and_totals_stay_exact() {
    let every_other: Vec<usize> = (0..200).map(|run| run * 2).collect();
    let outcome = compare_passes(2, |pass| {
        Ok::<_, ()>(if pass == 1 {
            pattern(4096 * 3)
        } else {
            altered(&every_other)
        })
    })
    .unwrap();
    let PassOutcome::Unstable(report) = outcome else {
        panic!("expected an unstable read");
    };
    assert_eq!(report.runs.len(), REPORTED_RUNS);
    assert_eq!(report.run_count, 200);
    assert_eq!(report.differing_bytes, 200);
    assert_eq!(report.last_address, Some(398));
}

#[test]
fn an_error_ends_the_read_at_once() {
    let mut reads = Vec::new();
    let outcome = compare_passes(5, |pass| {
        reads.push(pass);
        if pass == 2 {
            Err("unplugged")
        } else {
            Ok(pattern(64))
        }
    });
    assert_eq!(outcome, Err("unplugged"));
    assert_eq!(reads, [1, 2]);
}

fn request(chip: &str, operation: JobOperation, passes: Option<u8>) -> JobRequest {
    JobRequest {
        operation,
        chip_name: chip.into(),
        connection: ConnectionMethod::Zif,
        icsp_power: false,
        region: if chip.starts_with("ATF") {
            MemoryRegion::Fuses
        } else {
            MemoryRegion::Code
        },
        image: None,
        confirmed: false,
        passes,
        program: None,
        config: None,
        serial: None,
    }
}

#[test]
fn pass_counts_are_limited_to_reads_from_two_to_five() {
    for passes in 2..=5 {
        assert!(validate(&request("SST39SF040", JobOperation::Read, Some(passes))).is_ok());
    }
    for passes in [0, 1, 6] {
        assert!(validate(&request("SST39SF040", JobOperation::Read, Some(passes))).is_err());
    }
    assert!(validate(&request("SST39SF040", JobOperation::Verify, Some(2))).is_err());
    assert!(matches!(
        validate_request(
            &request("SST39SF040", JobOperation::BlankCheck, Some(2)),
            ModelProfile::new(ProgrammerModel::T48),
        ),
        Err(JobRejection::InvalidRequest { .. })
    ));
}

fn admitted(request: &JobRequest, profile: ModelProfile) -> bool {
    validate_request(request, profile).is_ok() && admit(request, profile).is_ok()
}

#[test]
fn stable_reads_are_admitted_exactly_where_read_is() {
    let chips = [
        "SST39SF040",
        "ATF22V10C",
        "ATF16V8B",
        "SST39SF040@PLCC32",
        "ATF16V8B@SOIC20",
        "AT28C256",
        "W25Q64FV",
        "628512",
        "AM27C1024@DIP40",
    ];
    for model in [
        ProgrammerModel::T48,
        ProgrammerModel::T56,
        ProgrammerModel::T76,
        ProgrammerModel::Tl866iiPlus,
    ] {
        let profile = ModelProfile::new(model);
        for chip in chips {
            let read = admitted(&request(chip, JobOperation::Read, None), profile);
            for passes in [2, 5] {
                let stable = admitted(&request(chip, JobOperation::Read, Some(passes)), profile);
                assert_eq!(stable, read, "{chip} on {model}");
            }
        }
    }
    let t48 = ModelProfile::new(ProgrammerModel::T48);
    assert!(admitted(
        &request("SST39SF040", JobOperation::Read, Some(2)),
        t48
    ));
    assert!(admitted(
        &request("ATF22V10C", JobOperation::Read, Some(2)),
        t48
    ));
    // Opened by the T48 memory family default.
    for opened in ["SST39SF040@PLCC32", "AT28C256", "W25Q64FV"] {
        assert!(admitted(&request(opened, JobOperation::Read, Some(2)), t48));
    }
    for refused in ["ATF750C-TEST", "628512", "PIC18F24J10(ISP)"] {
        assert!(!admitted(
            &request(refused, JobOperation::Read, Some(2)),
            t48
        ));
    }
    let t56 = ModelProfile::new(ProgrammerModel::T56);
    assert!(!admitted(
        &request("SST39SF040", JobOperation::Read, Some(2)),
        t56
    ));
}
