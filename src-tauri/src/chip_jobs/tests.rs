//! Request validation and result mapping.

use super::transfer::{blank_check_result, verification_result};
use super::*;

const QUALIFIED_CHIP: &str = "SST39SF040";

#[test]
fn jobs_are_unavailable_on_unqualified_models() {
    let request = JobRequest {
        operation: JobOperation::Read,
        chip_name: QUALIFIED_CHIP.into(),
        connection: ConnectionMethod::Zif,
        icsp_power: false,
        region: MemoryRegion::Code,
        image: None,
        confirmed: false,
        passes: None,
        program: None,
        config: None,
        serial: None,
    };
    assert!(validate_request(&request, ModelProfile::new(ProgrammerModel::T48)).is_ok());
    for model in [
        ProgrammerModel::T56,
        ProgrammerModel::T76,
        ProgrammerModel::Tl866iiPlus,
    ] {
        assert!(matches!(
            validate_request(&request, ModelProfile::new(model)),
            Err(JobRejection::Unavailable { .. })
        ));
    }
}

#[test]
fn job_requires_images_and_destructive_confirmation_and_rejects_other_targets() {
    let t48 = ModelProfile::new(ProgrammerModel::T48);
    let mut request = JobRequest {
        operation: JobOperation::Read,
        chip_name: QUALIFIED_CHIP.into(),
        connection: ConnectionMethod::Zif,
        icsp_power: false,
        region: MemoryRegion::Code,
        image: None,
        confirmed: false,
        passes: None,
        program: None,
        config: None,
        serial: None,
    };
    assert!(validate_request(&request, t48).is_ok());
    request.operation = JobOperation::Program;
    assert!(matches!(
        validate_request(&request, t48),
        Err(JobRejection::InvalidRequest { .. })
    ));
    request.image = Some(crate::jobs::BufferReference {
        id: "image".into(),
        revision: 1,
    });
    assert!(matches!(
        validate_request(&request, t48),
        Err(JobRejection::InvalidRequest { .. })
    ));
    request.confirmed = true;
    assert!(validate_request(&request, t48).is_ok());
    request.image = None;
    request.operation = JobOperation::ReadId;
    request.chip_name = "PIC18F24J10(ISP)".into();
    assert!(matches!(
        validate_request(&request, t48).and_then(|()| admit(&request, t48).map(|_| ())),
        Err(JobRejection::Unavailable { .. })
    ));
    // Over ICSP the in-circuit entry is admitted; a socket-only chip is not.
    request.connection = ConnectionMethod::Icsp;
    assert!(validate_request(&request, t48).is_ok());
    assert!(admit(&request, t48).is_ok());
    request.chip_name = QUALIFIED_CHIP.into();
    assert!(matches!(
        admit(&request, t48),
        Err(JobRejection::Unavailable { .. })
    ));
    // Target power is an ICSP setting.
    request.connection = ConnectionMethod::Zif;
    request.icsp_power = true;
    assert!(matches!(
        validate_request(&request, t48),
        Err(JobRejection::InvalidRequest { message }) if message == ICSP_POWER_IN_SOCKET
    ));
}

#[test]
fn program_over_icsp_always_checks_the_id_and_never_the_contacts() {
    let t48 = ModelProfile::new(ProgrammerModel::T48);
    let mut request = JobRequest {
        operation: JobOperation::Program,
        chip_name: "PIC18F24J10(ISP)".into(),
        connection: ConnectionMethod::Icsp,
        icsp_power: true,
        region: MemoryRegion::Code,
        image: Some(crate::jobs::BufferReference {
            id: "image".into(),
            revision: 1,
        }),
        confirmed: true,
        passes: None,
        program: None,
        config: None,
        serial: None,
    };
    for (contacts, id, accepted) in [
        (false, true, true),
        (true, true, false),
        (false, false, false),
    ] {
        request.program = Some(ProgramOptions {
            check_contacts: contacts,
            check_id: id,
            ..ProgramOptions::default()
        });
        assert_eq!(
            validate_request(&request, t48).is_ok(),
            accepted,
            "{contacts} {id}"
        );
    }
}

#[test]
fn verification_distinguishes_byte_mismatch_from_interruption() {
    assert_eq!(
        verification_result(
            Err(MiniproError::VerifyFailed {
                address: 0x7ffff,
                expected: 0x5a,
                actual: 0xff,
            }),
            JobOperation::Program,
            524_288,
        )
        .unwrap(),
        JobResult::VerificationMismatch {
            address: Some(0x7ffff),
            expected: Some(0x5a),
            actual: Some(0xff),
        }
    );
    assert!(matches!(
        verification_result(
            Err(MiniproError::NoProgrammerFound),
            JobOperation::Program,
            524_288,
        ),
        Err(MiniproError::NoProgrammerFound)
    ));
}

#[test]
fn blank_nonblank_and_operation_error_are_distinct() {
    assert_eq!(
        blank_check_result(Ok(()), 0xFF).unwrap(),
        JobResult::BlankCheck {
            blank_value: 0xFF,
            first_non_blank_address: None
        }
    );
    assert_eq!(
        blank_check_result(Err(MiniproError::NotBlank { address: 0 }), 0xFF).unwrap(),
        JobResult::BlankCheck {
            blank_value: 0xFF,
            first_non_blank_address: Some(0)
        }
    );
    assert!(matches!(
        blank_check_result(Err(MiniproError::NoProgrammerFound), 0xFF),
        Err(MiniproError::NoProgrammerFound)
    ));
}

fn request(chip_name: &str, operation: JobOperation, region: MemoryRegion) -> JobRequest {
    JobRequest {
        operation,
        chip_name: chip_name.into(),
        connection: ConnectionMethod::Zif,
        icsp_power: false,
        region,
        image: operation
            .uses_image()
            .then(|| crate::jobs::BufferReference {
                id: "image".into(),
                revision: 1,
            }),
        confirmed: operation.is_destructive(),
        passes: None,
        program: None,
        config: None,
        serial: None,
    }
}

fn admitted(request: &JobRequest) -> Result<(), JobRejection> {
    let t48 = ModelProfile::new(ProgrammerModel::T48);
    validate_request(request, t48)?;
    admit(request, t48).map(|_| ())
}

#[test]
fn destructive_jobs_on_family_default_entries_need_only_the_confirmation() {
    for operation in [JobOperation::Erase, JobOperation::Program] {
        let mut request = request("SST39SF010A", operation, MemoryRegion::Code);
        assert!(admitted(&request).is_ok(), "{operation:?}");
        request.confirmed = false;
        assert!(matches!(
            admitted(&request),
            Err(JobRejection::InvalidRequest { .. })
        ));
    }
    for operation in [
        JobOperation::Read,
        JobOperation::ReadId,
        JobOperation::BlankCheck,
        JobOperation::Verify,
        JobOperation::CheckContacts,
    ] {
        assert!(
            admitted(&request("SST39SF010A", operation, MemoryRegion::Code)).is_ok(),
            "{operation:?}"
        );
    }
    let admitted_default = admit(
        &request("SST39SF010A", JobOperation::Read, MemoryRegion::Code),
        ModelProfile::new(ProgrammerModel::T48),
    )
    .unwrap();
    assert!(admitted_default.library_write_sequence);
}

#[test]
fn explicit_rules_keep_their_own_write_sequence() {
    let erase = request(QUALIFIED_CHIP, JobOperation::Erase, MemoryRegion::Code);
    let Admitted {
        library_write_sequence,
        ..
    } = admit(&erase, ModelProfile::new(ProgrammerModel::T48)).unwrap();
    assert!(!library_write_sequence);
    assert!(admitted(&erase).is_ok());
    assert!(
        admitted(&request(
            "ATF22V10C",
            JobOperation::Erase,
            MemoryRegion::Fuses
        ))
        .is_ok()
    );
}

#[test]
fn confirmed_writes_are_still_refused_where_the_chip_cannot_be_written() {
    for name in ["AM29F002B@DIP32", "AT24C256"] {
        let erase = request(name, JobOperation::Erase, MemoryRegion::Code);
        assert!(
            matches!(admitted(&erase), Err(JobRejection::Unavailable { .. })),
            "{name}"
        );
    }
}

#[test]
fn program_options_that_could_leave_wrong_contents_are_refused() {
    let off = ProgramOptions {
        check_contacts: false,
        check_id: false,
        erase: false,
        blank_check: false,
        skip_blank: false,
        verify: false,
    };
    let with = |name: &str, operation, region, program| {
        let mut request = request(name, operation, region);
        request.program = Some(program);
        admitted(&request)
    };
    let program = JobOperation::Program;
    assert!(with(QUALIFIED_CHIP, program, MemoryRegion::Code, off).is_ok());
    let skip_blank = ProgramOptions {
        skip_blank: true,
        ..off
    };
    assert!(with(QUALIFIED_CHIP, program, MemoryRegion::Code, skip_blank).is_err());
    let checked = ProgramOptions {
        blank_check: true,
        ..skip_blank
    };
    assert!(with(QUALIFIED_CHIP, program, MemoryRegion::Code, checked).is_ok());
    assert!(with("ATF22V10C", program, MemoryRegion::Fuses, off).is_err());
    assert!(with(QUALIFIED_CHIP, JobOperation::Erase, MemoryRegion::Code, off).is_err());
}

#[test]
fn chips_without_electrical_erase_are_programmed_without_the_erase_step() {
    for name in ["AT24C256", "M27C256B@DIP28"] {
        let mut program = request(name, JobOperation::Program, MemoryRegion::Code);
        // Every step runs by default, the erase included.
        assert!(
            matches!(
                admitted(&program),
                Err(JobRejection::InvalidRequest { ref message }) if message == NO_ERASE_STEP
            ),
            "{name}"
        );
        program.program = Some(ProgramOptions {
            erase: false,
            ..ProgramOptions::default()
        });
        assert!(admitted(&program).is_ok(), "{name}");
    }
}

/// A job holds the programmer from its submission until its result is
/// stored: a second submission in between is refused before it is admitted
/// to any phase.
#[test]
fn a_second_job_is_refused_until_the_first_has_stored_its_result() {
    let hardware = HardwareLock::default();
    let jobs = Arc::new(ChipJobs::default());
    let traces = Arc::new(JobTraces::default());
    let (release, released) = std::sync::mpsc::channel::<()>();
    let id = launch(
        &jobs,
        hardware.reserve().unwrap(),
        tauri::ipc::Channel::new(|_| Ok(())),
        |id| traces.begin_self_test(id),
        None,
        move |_, _| {
            released.recv().unwrap();
            JobResult::Success {
                message: "done".into(),
            }
        },
    )
    .unwrap();
    assert!(matches!(hardware.reserve(), Err(JobRejection::Busy)));
    assert!(matches!(
        hardware.reserve_for_check(),
        Err(JobRejection::Busy)
    ));
    release.send(()).unwrap();
    let finished = || {
        jobs.history
            .lock()
            .unwrap()
            .statuses
            .iter()
            .any(|(job, status)| *job == id && matches!(status, JobStatus::Finished { .. }))
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !finished() {
        assert!(
            std::time::Instant::now() < deadline,
            "the job did not finish"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // The reservation is released once the result is stored.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while hardware.reserve().is_err() {
        assert!(
            std::time::Instant::now() < deadline,
            "the programmer stayed busy"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn the_eeprom_takes_read_verify_and_program_without_an_erase() {
    const MCU: &str = "ATMEGA328P@DIP28";
    let data = MemoryRegion::Data;
    for operation in [JobOperation::Read, JobOperation::Verify] {
        assert!(
            admitted(&request(MCU, operation, data)).is_ok(),
            "{operation:?}"
        );
    }
    for operation in [
        JobOperation::Erase,
        JobOperation::BlankCheck,
        JobOperation::ReadId,
        JobOperation::CheckContacts,
    ] {
        assert!(
            matches!(
                admitted(&request(MCU, operation, data)),
                Err(JobRejection::InvalidRequest { .. })
            ),
            "{operation:?}"
        );
    }

    // Every step runs by default, the erase of the whole chip included.
    let mut program = request(MCU, JobOperation::Program, data);
    assert!(matches!(
        admitted(&program),
        Err(JobRejection::InvalidRequest { ref message }) if message == EEPROM_WITHOUT_ERASE
    ));
    let steps = ProgramOptions {
        erase: false,
        blank_check: false,
        skip_blank: false,
        ..ProgramOptions::default()
    };
    for refused in [
        ProgramOptions {
            erase: true,
            ..steps
        },
        ProgramOptions {
            blank_check: true,
            ..steps
        },
    ] {
        program.program = Some(refused);
        assert!(admitted(&program).is_err());
    }
    program.program = Some(steps);
    assert!(admitted(&program).is_ok());

    // The code memory is still erased and written as on any chip.
    assert!(admitted(&request(MCU, JobOperation::Program, MemoryRegion::Code)).is_ok());
    assert!(admitted(&request(MCU, JobOperation::Erase, MemoryRegion::Code)).is_ok());

    // A chip without an EEPROM has no data region, and an MCU no fuse map.
    for (name, region) in [(QUALIFIED_CHIP, data), (MCU, MemoryRegion::Fuses)] {
        assert!(
            matches!(
                admitted(&request(name, JobOperation::Read, region)),
                Err(JobRejection::InvalidRequest { .. })
            ),
            "{name}"
        );
    }
}

fn rejection_message(result: Result<(), JobRejection>) -> String {
    match result {
        Err(JobRejection::InvalidRequest { message } | JobRejection::Unavailable { message }) => {
            message
        }
        other => panic!("expected a rejection, got {other:?}"),
    }
}

#[test]
fn write_config_carries_its_values_and_confirms_risky_changes() {
    use crate::mcu_config::{ACCESS_RISK_UNCONFIRMED, ConfigValue, ConfigWrite};
    const MCU: &str = "ATMEGA328P@DIP28";
    let value = |name: &str, value| ConfigValue {
        name: name.into(),
        value,
    };
    let observed = vec![
        value("lfuse", 0x62),
        value("hfuse", 0xd9),
        value("efuse", 0xff),
        value("lock", 0xff),
    ];
    let write = |proposed, access_risk_confirmed| ConfigWrite {
        observed: observed.clone(),
        proposed,
        access_risk_confirmed,
    };

    assert!(admitted(&request(MCU, JobOperation::ReadConfig, MemoryRegion::Code)).is_ok());
    let mut job = request(MCU, JobOperation::WriteConfig, MemoryRegion::Code);
    assert!(admitted(&job).is_err(), "no values");
    job.config = Some(write(vec![value("efuse", 0xfd)], false));
    assert!(admitted(&job).is_ok(), "efuse is not risky");
    job.confirmed = false;
    assert!(admitted(&job).is_err(), "unconfirmed write");
    job.confirmed = true;
    job.config = Some(write(vec![value("hfuse", 0x59)], false));
    assert_eq!(rejection_message(admitted(&job)), ACCESS_RISK_UNCONFIRMED);
    job.config = Some(write(vec![value("hfuse", 0x59)], true));
    assert!(admitted(&job).is_ok());
    job.region = MemoryRegion::Data;
    assert!(admitted(&job).is_err(), "not a memory region job");

    let mut read = request(MCU, JobOperation::Read, MemoryRegion::Code);
    read.config = job.config.clone();
    assert!(admitted(&read).is_err(), "values on a read");
    assert!(
        admitted(&request(
            QUALIFIED_CHIP,
            JobOperation::ReadConfig,
            MemoryRegion::Code
        ))
        .is_err()
    );
}
