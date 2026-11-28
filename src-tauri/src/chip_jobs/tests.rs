//! Request validation and result mapping.

use super::*;

const QUALIFIED_CHIP: &str = "SST39SF040";

#[test]
fn jobs_are_unavailable_on_unqualified_models() {
    let request = JobRequest {
        operation: JobOperation::Read,
        chip_name: QUALIFIED_CHIP.into(),
        connection: ConnectionMethod::Zif,
        region: "code".into(),
        image: None,
        confirmed: false,
        passes: None,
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
        region: "code".into(),
        image: None,
        confirmed: false,
        passes: None,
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
    request.chip_name = "SST39SF040@PLCC32".into();
    assert!(matches!(
        validate_request(&request, t48),
        Err(JobRejection::Unavailable { .. })
    ));
    request.chip_name = QUALIFIED_CHIP.into();
    request.connection = ConnectionMethod::Icsp;
    assert!(matches!(
        validate_request(&request, t48),
        Err(JobRejection::InvalidRequest { .. })
    ));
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
