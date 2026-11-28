//! Result mapping and auto-find admission.

use minipro_core::{
    device::{Device, ProgrammerModel},
    protocol::LogicTestResult,
};

use super::{
    auto_find::{self, AutoFindRequest, UNCONFIRMED, UNKNOWN_SUPPLY},
    detail,
    report::{self, Expected, Observed, PinMismatch},
};
use crate::{jobs::JobRejection, model_profile::ModelProfile, support};

fn t48() -> ModelProfile {
    ModelProfile::new(ProgrammerModel::T48)
}

fn chip(name: &str) -> Device {
    support::find(name, ProgrammerModel::T48).unwrap()
}

/// The two passes a chip reads: a working chip shows each expected level,
/// and a high-Z pin follows the pull resistors. `fault` overrides a pin
/// (one-based) in a vector with `(pull-up pass, pull-down pass)`.
fn passes(
    chip: &Device,
    errors: u32,
    fault: impl Fn(usize, u16) -> Option<(u8, u8)>,
) -> LogicTestResult {
    let pins = usize::from(chip.package_details.pin_count);
    let vectors = chip.vectors.clone().unwrap();
    let (mut step1, mut step2) = (Vec::new(), Vec::new());
    for (cell, &state) in vectors.iter().enumerate() {
        let (up, down) = fault(cell / pins, (cell % pins) as u16 + 1).unwrap_or(match state {
            3 => (1, 1),
            5 => (1, 0),
            _ => (0, 0),
        });
        step1.push(up);
        step2.push(down);
    }
    LogicTestResult {
        pin_count: pins as u16,
        vector_count: chip.vector_count as u16,
        vectors,
        step1,
        step2,
        errors,
        pass: errors == 0,
    }
}

#[test]
fn a_working_part_passes_with_every_output_checked() {
    let gate = chip("7400");
    let report = report::map(&passes(&gate, 0, |_, _| None), &gate, t48()).unwrap();
    assert!(report.passed);
    assert_eq!((report.pin_count, report.vector_count), (14, 4));
    assert_eq!(report.mismatch_count, 0);
    assert!(report.failing_vectors.is_empty());
    assert!(report.failing_pins.is_empty());
    // The four NAND outputs.
    assert_eq!(report.checked_pins, [3, 6, 8, 11]);
}

#[test]
fn a_failing_part_names_each_vector_and_pin() {
    let gate = chip("7400");
    // Pin 3 stuck high: wrong where vector 3 expects it low. Pin 8 open:
    // it follows the pull resistors, wrong in all four vectors.
    let result = passes(&gate, 5, |vector, pin| match (vector, pin) {
        (_, 3) => Some((1, 1)),
        (_, 8) => Some((1, 0)),
        _ => None,
    });
    let report = report::map(&result, &gate, t48()).unwrap();
    assert!(!report.passed);
    assert_eq!(report.mismatch_count, 5);
    assert_eq!(report.failing_pins, [3, 8]);
    let vectors: Vec<_> = report.failing_vectors.iter().map(|v| v.vector).collect();
    assert_eq!(vectors, [0, 1, 2, 3]);
    let open = PinMismatch {
        pin: 8,
        socket_pin: Some(34),
        expected: Expected::High,
        observed: Observed::Floating,
    };
    assert_eq!(report.failing_vectors[0].pins, std::slice::from_ref(&open));
    assert_eq!(
        report.failing_vectors[0].pattern,
        "0 0 H 0 0 H G H 0 0 H 0 0 V"
    );
    assert_eq!(
        report.failing_vectors[3].pins,
        [
            PinMismatch {
                pin: 3,
                socket_pin: Some(3),
                expected: Expected::Low,
                observed: Observed::High,
            },
            PinMismatch {
                expected: Expected::Low,
                ..open
            },
        ]
    );
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["failingVectors"][3]["pins"][0]["observed"], "high");
    assert_eq!(json["failingVectors"][3]["pins"][1]["socketPin"], 34);
}

#[test]
fn a_high_z_output_must_follow_both_pulls() {
    // The 7401's open-collector outputs are Z when off.
    let gate = chip("7401");
    let result = passes(&gate, 0, |_, _| None);
    assert!(report::map(&result, &gate, t48()).unwrap().passed);
    let z = gate
        .vectors
        .as_deref()
        .unwrap()
        .iter()
        .position(|&s| s == 5)
        .unwrap();
    let pins = usize::from(gate.package_details.pin_count);
    let driven_low = passes(&gate, 1, |vector, pin| {
        (vector * pins + usize::from(pin) - 1 == z).then_some((0, 0))
    });
    let report = report::map(&driven_low, &gate, t48()).unwrap();
    let mismatch = &report.failing_vectors[0].pins[0];
    assert_eq!(
        (mismatch.expected, mismatch.observed),
        (Expected::HighZ, Observed::Low)
    );
}

#[test]
fn inconsistent_results_are_refused() {
    let gate = chip("7400");
    let mut short = passes(&gate, 0, |_, _| None);
    short.step2.pop();
    assert!(report::map(&short, &gate, t48()).is_err());
    // A library count that disagrees with the pins.
    let miscounted = passes(&gate, 0, |_, pin| (pin == 3).then_some((1, 1)));
    assert!(report::map(&miscounted, &gate, t48()).is_err());
}

#[test]
fn the_inspector_names_the_vectors_and_power_pins() {
    let detail = serde_json::to_value(detail(&chip("7400")).unwrap()).unwrap();
    assert_eq!(detail["vectorCount"], 4);
    assert_eq!(detail["vectors"].as_array().unwrap().len(), 4);
    assert_eq!(detail["vectors"][0], "0 0 H 0 0 H G H 0 0 H 0 0 V");
    assert_eq!(detail["supply"], "5");
    assert_eq!(detail["supplyPins"], serde_json::json!([14]));
    assert_eq!(detail["groundPins"], serde_json::json!([7]));
    assert!(super::detail(&chip("SST39SF040")).is_none());
}

fn request(pin_count: u8, supply: Option<&str>, confirmed: bool) -> AutoFindRequest {
    AutoFindRequest {
        pin_count,
        supply: supply.map(Into::into),
        confirmed,
    }
}

fn rejection(request: &AutoFindRequest, profile: ModelProfile) -> JobRejection {
    auto_find::admit(request, profile).err().unwrap()
}

#[test]
fn auto_find_needs_a_confirmation_a_library_voltage_and_a_catalog_pin_count() {
    let (candidates, vcc) = auto_find::admit(&request(14, None, true), t48()).unwrap();
    assert_eq!(candidates.len(), 116);
    assert!(
        candidates
            .iter()
            .all(|chip| chip.package_details.pin_count == 14)
    );
    assert_eq!(vcc, None);
    let (_, vcc) = auto_find::admit(&request(14, Some("3.3"), true), t48()).unwrap();
    assert_eq!(vcc, Some(0x01));

    assert_eq!(
        rejection(&request(14, None, false), t48()),
        JobRejection::InvalidRequest {
            message: UNCONFIRMED.into()
        }
    );
    for supply in ["4.5", "5V", ""] {
        assert_eq!(
            rejection(&request(14, Some(supply), true), t48()),
            JobRejection::InvalidRequest {
                message: UNKNOWN_SUPPLY.into()
            },
            "{supply}"
        );
    }
    assert!(matches!(
        rejection(&request(18, None, true), t48()),
        JobRejection::Unavailable { .. }
    ));
    for model in [ProgrammerModel::T56, ProgrammerModel::T76] {
        assert_eq!(
            rejection(&request(14, None, true), ModelProfile::new(model)),
            JobRejection::Unavailable {
                message: support::UNQUALIFIED_MODEL.into()
            }
        );
    }
}

#[test]
fn auto_find_options_come_from_the_catalog_and_the_library() {
    let options = serde_json::to_value(auto_find::options(t48()).unwrap()).unwrap();
    assert_eq!(options["reason"], serde_json::Value::Null);
    assert_eq!(
        options["supplies"],
        serde_json::json!(["5", "3.3", "2.5", "1.8"])
    );
    let counts: Vec<_> = options["pinCounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|option| {
            (
                option["pins"].as_u64().unwrap(),
                option["candidates"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        counts,
        [
            (8, 2),
            (14, 116),
            (16, 147),
            (20, 40),
            (24, 11),
            (28, 1),
            (40, 2)
        ]
    );
    // 14-pin candidates power four different pin pairs.
    let fourteen = &options["pinCounts"][1];
    assert_eq!(fourteen["catalogSupplies"], serde_json::json!(["5"]));
    let layouts = fourteen["powerLayouts"].as_array().unwrap();
    assert_eq!(layouts.len(), 4);
    assert_eq!(layouts[0]["supplyPins"], serde_json::json!([14]));
    assert_eq!(layouts[0]["groundPins"], serde_json::json!([7]));
    assert!(layouts[0]["candidates"].as_u64().unwrap() > 80);

    let other =
        serde_json::to_value(auto_find::options(ModelProfile::new(ProgrammerModel::T56)).unwrap())
            .unwrap();
    assert_eq!(other["reason"], support::UNQUALIFIED_MODEL);
    assert_eq!(other["pinCounts"], serde_json::json!([]));
}
