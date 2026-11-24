use std::panic::{AssertUnwindSafe, catch_unwind};

/// Always attempt cleanup, including when beginning the transaction fails or panics.
pub fn run<H, T, E>(
    handle: &mut H,
    operation: impl FnOnce(&mut H) -> Result<T, E>,
    cleanup: impl FnOnce(&mut H) -> Result<(), E>,
) -> Result<T, TransactionError<E>> {
    let result = catch_unwind(AssertUnwindSafe(|| operation(handle)));
    let cleanup_result = catch_unwind(AssertUnwindSafe(|| cleanup(handle)));
    match cleanup_result {
        Err(_) => return Err(TransactionError::CleanupPanicked),
        Ok(Err(error)) => return Err(TransactionError::Cleanup(error)),
        Ok(Ok(())) => {}
    }
    match result {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(TransactionError::Operation(error)),
        Err(_) => Err(TransactionError::OperationPanicked),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum TransactionError<E> {
    Operation(E),
    OperationPanicked,
    Cleanup(E),
    CleanupPanicked,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn cleanup_runs_after_operation_failure_and_panic() {
        let calls = Cell::new(0);
        let result = run(
            &mut (),
            |_| Err::<(), _>("begin failed"),
            |_| {
                calls.set(calls.get() + 1);
                Ok(())
            },
        );
        assert_eq!(result, Err(TransactionError::Operation("begin failed")));
        let result = run(
            &mut (),
            |_| -> Result<(), &str> { panic!("operation panic") },
            |_| {
                calls.set(calls.get() + 1);
                Ok(())
            },
        );
        assert_eq!(result, Err(TransactionError::OperationPanicked));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn cleanup_failure_takes_precedence_over_operation_result() {
        let result = run(
            &mut (),
            |_| Err::<(), _>("operation failed"),
            |_| Err("cleanup failed"),
        );
        assert_eq!(result, Err(TransactionError::Cleanup("cleanup failed")));
        let result = run(
            &mut (),
            |_| Ok::<_, &str>(42),
            |_| -> Result<(), &str> { panic!("cleanup panic") },
        );
        assert_eq!(result, Err(TransactionError::CleanupPanicked));
    }
}
