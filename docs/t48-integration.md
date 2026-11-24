# T48 integration spike

## Current interface

The Tauri commands `check_programmer`, `search_catalog`, and `chip_detail` return JSON using camelCase fields. `check_programmer` opens the first programmer and reports its actual model and firmware; `supported` is true only for a T48. An error means the device could not be opened or interrogated, not necessarily that no device is connected.

`search_catalog` searches the model-filtered T48 catalog and returns at most 100 entries sorted by exact catalog name. `chip_detail` resolves that name for the T48 and returns its manufacturer, code memory size in bytes, pin count, raw adapter code, expected electronic ID when specified, and action availability. Adapter codes are database values, not verified placement instructions. Catalog entries and expected IDs are not evidence of hardware validation. All operations remain unavailable until a specific part and operation have been validated.

## Job contract to implement

A job must capture an immutable exact catalog entry, connection method, region, and (for image operations) buffer revision. Submission returns a job ID or a typed rejection, including a busy rejection. Queries and progress events identify the job and report phase (`preflight`, `erase`, `transfer`, `verification`, or `cleanup`), with optional completed and total bytes. Terminal results distinguish success, verification mismatch (address and bytes when available), and operation error. Do not publish a read buffer until the read and cleanup both succeed. One shared hardware owner must serialize jobs and connection checks. Recheck the detected model and capabilities inside the worker.

`MiniproHandle::begin_transaction` can fail after its protocol has begun the transaction, before setting its `device` field. Cleanup therefore must be attempted even when begin fails; a cleanup failure invalidates the handle. `read_chip_buffer` requires an active transaction and returns the complete buffer in memory. Hardware reads must not be enabled until exact package, adapter, placement and a known reference chip have been confirmed. Device names may include package suffixes; retain the exact catalog name throughout.

## Hardware validation pending

On 2026-11-24, macOS detected a T48 connected through a USB hub, and `MiniproHandle::open()` successfully reported model T48 and firmware 00.1.39. Opening the USB device required running outside the restricted execution sandbox. The handle was dropped after the probe; no chip transaction was started.

A chip read remains pending. Record the exact chip and package, adapter and placement, reference contents, read result, and transaction teardown result here after a physical run. This spike remains incomplete until that run succeeds. No write, erase, or read capability is inferred from database presence.

On 2026-11-24, an AS6C4008-55PCN was installed for a user-authorized destructive SRAM test with the `628512` Standard SRAM profile. The profile has no pin-contact map. The test process panicked with an OS thread creation error (`WouldBlock`) before producing any pattern results; its exact hardware progress is unknown. A separate connection subsequently sent `end_transaction` successfully. This is not a chip pass or failure, and the SRAM contents are unknown. Investigate the thread failure before another run. The chip was not established as known-good, so it cannot qualify the profile even if a later test passes.

The locked `minipro-core` 0.14.1 USB timeout implementation starts a new sleeping thread for each transfer, including a six-minute timer for incoming transfers. Accumulation of these timer threads is a plausible cause of the thread creation failure during a large SRAM test, but the panic output does not establish the precise call site. Resolve and verify the timeout behavior and panic-safe cleanup before retrying.

A repeat test on 2026-11-24 used a temporary local patch that cancels and joins USB timer threads after each transfer, plus a panic handler that attempts cleanup. All five 512 KiB patterns ran in one transaction and cleanup succeeded. Results: `0x00` failed at `0x000000` (expected `0x00`, actual `0x04`); `0xFF` passed; `0x55` passed; `0xAA` failed at `0x000000` (expected `0xAA`, actual `0xAE`); address-as-data failed at `0x000000` (expected `0x00`, actual `0x04`). This is a 2/5 result for this setup, not proof of a defective chip or of a validated profile: placement, contact, and the unvalidated profile can also affect the outcome. The library reports only the first mismatch per pattern. This test used a temporary timer patch; the same cancellation approach is now integrated in the vendored dependency.

A second SRAM, described by the user as known-good, was tested on 2026-11-24 with the same T48, firmware, `628512` profile, and temporary timer patch. All five patterns (`0x00`, `0xFF`, `0x55`, `0xAA`, and address-as-data) passed across 524,288 bytes each, and transaction cleanup succeeded. The exact marking of this second chip was not recorded; confirm it before treating this run as validation of a specific part.

## SRAM diagnostics implementation

BurnKit vendors `minipro-core` 0.14.1 under `src-tauri/vendor/minipro-core` to fix the per-transfer timer thread accumulation. Timer workers are cancelled and joined as soon as a transfer completes. The SRAM diagnostic supports only the 628512 profile, requires operator confirmation, serializes programmer access, and attempts transaction cleanup even after a panic or partially failed begin. A cleanup error blocks further hardware access until BurnKit is restarted and the programmer is disconnected and reconnected. The known-good second chip’s exact marking remains unconfirmed, so part-specific qualification remains open.
