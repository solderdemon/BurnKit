use minipro_core::{
    HardwareCheckReport, SelfTestGroup,
    device::ProgrammerModel,
    protocol::self_test::{DriverCheck, OvercurrentTrip, SelfTestGroupResult},
};

use super::{
    SelfTestRequest, UNCONFIRMED, UNSUPPORTED_MODEL, admit,
    report::{DriverPin, Group, map},
};
use crate::{jobs::JobRejection, model_profile::ModelProfile};

fn check(pin: u8, state_ok: Option<bool>, followers: &[u8]) -> DriverCheck {
    DriverCheck {
        pin,
        state_ok,
        followers: followers.to_vec(),
    }
}

fn group(group: SelfTestGroup, checks: Vec<DriverCheck>) -> SelfTestGroupResult {
    SelfTestGroupResult { group, checks }
}

fn clean_run() -> HardwareCheckReport {
    HardwareCheckReport {
        groups: vec![
            group(SelfTestGroup::Vpp, vec![check(1, Some(true), &[])]),
            group(SelfTestGroup::Vcc, vec![check(1, Some(true), &[])]),
            group(
                SelfTestGroup::Gnd,
                vec![check(1, Some(true), &[]), check(56, None, &[])],
            ),
            group(SelfTestGroup::Logic0, vec![check(1, Some(true), &[])]),
            group(SelfTestGroup::Logic1, vec![check(1, Some(true), &[])]),
        ],
        overcurrent_trip: None,
        vpp_protection_ok: Some(true),
        vcc_protection_ok: Some(true),
        errors: 0,
    }
}

#[test]
fn a_clean_run_passes_with_no_failing_pins() {
    let report = map(&clean_run());
    assert!(report.passed);
    assert!(report.completed);
    assert_eq!(report.groups.len(), 5);
    assert_eq!(report.groups[2].group, Group::Gnd);
    assert_eq!(report.groups[2].tested, 2);
    assert!(report.groups.iter().all(|group| group.failures.is_empty()));
    assert!(report.failing_zif_pins.is_empty());
    assert!(report.failing_icsp_pins.is_empty());
}

#[test]
fn failures_name_the_driver_the_test_and_the_followers() {
    let mut run = clean_run();
    // VCC driver 9 does not reach the level; ZIF pin 5 and ICSP J6 read
    // low whenever a GND driver is on.
    run.groups[1] = group(
        SelfTestGroup::Vcc,
        vec![check(9, Some(false), &[]), check(10, Some(true), &[])],
    );
    run.groups[2] = group(
        SelfTestGroup::Gnd,
        vec![check(1, Some(true), &[5, 46]), check(2, Some(true), &[5])],
    );
    run.errors = 4;
    let report = map(&run);
    assert!(!report.passed);
    assert!(report.completed);
    let vcc = &report.groups[1];
    assert_eq!(vcc.group, Group::Vcc);
    assert_eq!(vcc.tested, 2);
    assert_eq!(vcc.failures.len(), 1);
    assert_eq!(vcc.failures[0].pin, DriverPin::new(9));
    assert!(vcc.failures[0].wrong_level);
    let gnd = &report.groups[2];
    assert_eq!(gnd.failures.len(), 2);
    assert!(!gnd.failures[0].wrong_level);
    assert_eq!(
        gnd.failures[0].followers,
        [
            DriverPin {
                driver: 5,
                zif: Some(5),
                icsp: None
            },
            DriverPin {
                driver: 46,
                zif: None,
                icsp: Some(6)
            }
        ]
    );
    // The drivers that merely saw a follower are not marked.
    assert_eq!(report.failing_zif_pins, [5, 9]);
    assert_eq!(report.failing_icsp_pins, [6]);
    assert_eq!(report.error_count, 4);
}

#[test]
fn an_overcurrent_trip_stops_the_report_where_the_test_stopped() {
    let run = HardwareCheckReport {
        groups: vec![
            group(SelfTestGroup::Vpp, vec![check(1, Some(true), &[])]),
            group(SelfTestGroup::Vcc, vec![check(1, Some(true), &[])]),
        ],
        overcurrent_trip: Some(OvercurrentTrip {
            group: SelfTestGroup::Vcc,
            pin: 30,
        }),
        vpp_protection_ok: None,
        vcc_protection_ok: None,
        errors: 0,
    };
    let report = map(&run);
    assert!(!report.passed);
    assert!(!report.completed);
    let trip = report.overcurrent_trip.unwrap();
    assert_eq!(trip.group, Group::Vcc);
    assert_eq!(trip.pin.zif, Some(30));
    assert_eq!(report.failing_zif_pins, [30]);
    assert_eq!(report.vpp_protection, None);
}

#[test]
fn a_protection_that_does_not_trip_fails_the_test() {
    let mut run = clean_run();
    run.vcc_protection_ok = Some(false);
    run.errors = 1;
    let report = map(&run);
    assert!(!report.passed);
    assert!(report.completed);
    assert_eq!(report.vcc_protection, Some(false));
    assert!(report.failing_zif_pins.is_empty());
}

#[test]
fn driver_numbers_map_to_zif_and_icsp_pins() {
    assert_eq!(DriverPin::new(40).zif, Some(40));
    assert_eq!(DriverPin::new(40).icsp, None);
    assert_eq!(DriverPin::new(41).icsp, Some(1));
    assert_eq!(DriverPin::new(56).icsp, Some(16));
}

#[test]
fn the_backend_refuses_without_the_empty_socket_confirmation() {
    let t48 = ModelProfile::new(ProgrammerModel::T48);
    let refused = admit(
        &SelfTestRequest {
            socket_empty_confirmed: false,
        },
        t48,
    );
    assert_eq!(
        refused,
        Err(JobRejection::InvalidRequest {
            message: UNCONFIRMED.into()
        })
    );
    assert!(
        admit(
            &SelfTestRequest {
                socket_empty_confirmed: true
            },
            t48
        )
        .is_ok()
    );
    // A request without the field does not deserialize, so it never runs.
    let missing: Result<SelfTestRequest, _> = serde_json::from_str("{}");
    assert!(missing.is_err());
}

#[test]
fn other_models_are_refused_even_when_confirmed() {
    for model in [
        ProgrammerModel::T56,
        ProgrammerModel::T76,
        ProgrammerModel::Tl866iiPlus,
    ] {
        assert_eq!(
            admit(
                &SelfTestRequest {
                    socket_empty_confirmed: true
                },
                ModelProfile::new(model)
            ),
            Err(JobRejection::Unavailable {
                message: UNSUPPORTED_MODEL.into()
            })
        );
    }
}
