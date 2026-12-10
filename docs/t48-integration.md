# T48 integration spike

## Current interface

The Tauri commands `check_programmer`, `search_catalog`, and `chip_detail` return JSON using camelCase fields. `check_programmer` opens the first programmer and reports its actual model and firmware; `supported` is true only for a T48. An error means the device could not be opened or interrogated, not necessarily that no device is connected.

`search_catalog` searches the model-filtered T48 catalog and returns at most 100 entries sorted by exact catalog name. `chip_detail` resolves that name for the T48 and returns its manufacturer, code memory size in bytes, pin count, raw adapter code, expected electronic ID when specified, and action availability. Catalog entries and expected IDs describe the database. The base SST39SF040 profile includes a verified direct ZIF placement and enables Read, Read ID, and Blank Check. The app uses the bundled profile for these operations and for Verify, Program, and Erase.

## Job contract

The desktop app starts chip jobs with `start_job` and queries their result with `job_status`. A job owns the programmer from submission until its result is published. Connection checks and SRAM diagnostics use the same reservation. Read-only results report a completed dump, expected and observed IDs, blank status and the first non-blank address, failed chip contacts, or an operation error.

Submission captures the exact profile and code region for a ZIF operation and returns a job ID or a typed rejection. The worker rechecks the programmer model, checks contacts and electronic ID, and emits preflight, transfer, and cleanup progress. The dump is published after both the full read and transaction cleanup succeed.

Verify and Program capture an immutable revision of the selected buffer before opening the programmer. A dump must match the 524,288-byte code region exactly. A loaded image may be shorter and is padded with `0xFF` to the full region before the job starts; an image larger than the region is rejected. Program and Erase require confirmation and a passing contact and ID check. Program erases, checks blank, writes, and verifies the full code region, including the padding. Erase checks blank after erasing. Success requires transaction cleanup. A USB error after erase begins leaves the target contents uncertain and requires another connection check before a new request.

`MiniproHandle::begin_transaction` can fail after its protocol has begun the transaction, before setting its `device` field. Cleanup therefore must be attempted even when begin fails; a cleanup failure invalidates the session until a connection check succeeds on a reconnected programmer. `read_chip_buffer` requires an active transaction and returns the complete buffer in memory. Hardware reads must not be enabled until exact package, adapter, placement and a known reference chip have been confirmed. Device names may include package suffixes; retain the exact catalog name throughout.

## Hardware validation pending

On 2026-11-24, macOS detected a T48 connected through a USB hub, and `MiniproHandle::open()` successfully reported model T48 and firmware 00.1.39. Opening the USB device required running outside the restricted execution sandbox. The handle was dropped after the probe; no chip transaction was started.

The later SST39SF040 read documented below completes the integration spike's hardware read. No write, erase, or read capability is inferred from database presence; validation of other chips and operations remains pending.

On 2026-11-24, an AS6C4008-55PCN was installed for a user-authorized destructive SRAM test with the `628512` Standard SRAM profile. The profile has no pin-contact map. The test process panicked with an OS thread creation error (`WouldBlock`) before producing any pattern results; its exact hardware progress is unknown. A separate connection subsequently sent `end_transaction` successfully. This is not a chip pass or failure, and the SRAM contents are unknown. Investigate the thread failure before another run. The chip was not established as known-good, so it cannot qualify the profile even if a later test passes.

The locked `minipro-core` 0.14.1 USB timeout implementation starts a new sleeping thread for each transfer, including a six-minute timer for incoming transfers. Accumulation of these timer threads is a plausible cause of the thread creation failure during a large SRAM test, but the panic output does not establish the precise call site. Resolve and verify the timeout behavior and panic-safe cleanup before retrying.

A repeat test on 2026-11-24 used a temporary local patch that cancels and joins USB timer threads after each transfer, plus a panic handler that attempts cleanup. All five 512 KiB patterns ran in one transaction and cleanup succeeded. Results: `0x00` failed at `0x000000` (expected `0x00`, actual `0x04`); `0xFF` passed; `0x55` passed; `0xAA` failed at `0x000000` (expected `0xAA`, actual `0xAE`); address-as-data failed at `0x000000` (expected `0x00`, actual `0x04`). This is a 2/5 result for this setup, not proof of a defective chip or of a validated profile: placement, contact, and the unvalidated profile can also affect the outcome. The library reports only the first mismatch per pattern. This test used a temporary timer patch; the same cancellation approach is now integrated in the vendored dependency.

A second SRAM, described by the user as known-good, was tested on 2026-11-24 with the same T48, firmware, `628512` profile, and temporary timer patch. All five patterns (`0x00`, `0xFF`, `0x55`, `0xAA`, and address-as-data) passed across 524,288 bytes each, and transaction cleanup succeeded. The exact marking of this second chip was not recorded; confirm it before treating this run as validation of a specific part.

## SRAM diagnostics implementation

BurnKit vendors `minipro-core` 0.14.1 under `src-tauri/vendor/minipro-core` to fix the per-transfer timer thread accumulation. Timer workers are cancelled and joined as soon as a transfer completes. **Test Chip…** offers the bundled `628512`, `62256`, and `6264` profiles by exact DIP part number. Data bus and Address bus are quick tests. Memory cells uses the firmware Unit test on the qualified AS6C4008-55PCN and T48 firmware 00.1.39. On the other profiles or firmware versions, Memory cells uses the host-side patterns. The diagnostic serializes programmer access and attempts transaction cleanup after a panic or partially failed begin. A cleanup or USB communication error blocks further jobs until the programmer is disconnected, reconnected, and a connection check succeeds. [MiniPro T48 SRAM request](https://gitlab.com/DavidGriffith/minipro/-/raw/master/src/t48.c#L638) · [MiniPro SRAM result decoding](https://gitlab.com/DavidGriffith/minipro/-/raw/master/src/minipro.c#L604)

On 2026-11-26, the operator confirmed AS6C4008-55PCN and pin 1 in ZIF 1 at the USB end. BurnKit's macOS debug build ran the four data fills and all three address-byte patterns on a T48 with firmware 00.1.39. All seven passed across 524,288 bytes and transaction cleanup succeeded. With the same chip installed, the revised BurnKit interface passed Data bus and Address bus together. The combined run with the host-side patterns passed in 64.5 seconds.

On the same chip and firmware, the Unit command took 10.1 seconds. Readback from seeded addresses at the beginning, middle, and near the end of memory showed the Unit test's final `0xAA` fill. The separate increment mode left the expected incrementing sequence. In the updated BurnKit macOS debug build, Data bus, Address bus, and firmware Memory cells passed together in 10.8 seconds, with successful transaction cleanup.

The operator also reported that BurnKit detected faulty SRAM and that Xgpro detected the fault in the same comparison.

On 2026-11-24, the user identified the installed SRAM as AS6C4008-55PCN and confirmed proceeding with the destructive test. A separate validation runner using BurnKit's vendored `minipro-core` tested the `628512` profile on a T48 with firmware 00.1.39. All five patterns passed across 524,288 bytes and transaction cleanup succeeded. The adapter and precise socket placement were not recorded. This records the SRAM test result, not the separate read spike or other chip operations.

On 2026-11-24, a user-identified AS6C62256-55PCN installed directly in the ZIF socket was read using the `62256` Standard SRAM profile on T48 firmware 00.1.39. The read returned 32,768 bytes and transaction cleanup succeeded. Compared with the 21,892-byte `rosco_m68k_odd.rom` reference, 21,665 bytes differed; the first mismatch at address `0x0000` was expected `0x0F`, actual `0xFF`. As SRAM is volatile, this mismatch does not establish a read fault or provide a known-reference validation. Exact socket placement was not recorded.

In a separate user-approved run on the same setup, the reference file padded with `0xFF` to 32,768 bytes was written using `write_chip_bytes` and verified in the same powered transaction. The write call returned successfully, but verification failed at address `0x0000` (expected `0x0F`, actual `0xFF`); cleanup succeeded. This is not a successful programming or reference-read validation. The cause is undetermined and can include placement, contact, chip, or profile issues.

The user observed that the second programmer LED did not light during that write. The software issued transaction and write commands, but the USB calls returning successfully do not establish that the chip was powered or that data reached it. The meaning of that LED during this operation has not been verified.

The user subsequently clarified that the installed chip was an SST39SF040, not the previously identified SRAM. The two preceding `62256`-profile results therefore cannot be attributed reliably to an AS6C62256 or used to assess either chip.

On 2026-11-24, using the base `SST39SF040` T48 catalog entry and a directly inserted chip, a read-only run on firmware 00.1.39 reported electronic ID `0xBFB7`, matching the catalog. It read 524,288 bytes and successfully ended the transaction. The first 21,892 bytes matched `rosco_m68k_odd.rom` byte for byte; the remaining bytes had no supplied reference. This validates that reference range, not the entire dump or any write operation.

The user's subsequent photo shows the marking `39SF040 70-4C-PH` on a 32-pin DIP package, inserted directly into the T48 ZIF socket with no adapter. The notch and pin-1 dot face the USB connector and LEDs, away from the socket lever. The photo documents the observed setup; it does not establish placement instructions for other packages or parts.


## SRAM test on the AS6C62256 and AS6C6264

On 2026-12-09, the operator reported that BurnKit's SRAM test on a physical T48 passes known-good AS6C62256-55PCN and AS6C6264-55PCN chips with the `62256` and `6264` profiles, and fails the faulty chips of the same parts. The firmware, the chip markings of each run, the tests selected, and the socket placement were not recorded; the tier data assumes firmware 00.1.39, the tested version, and DIP-28 directly in the ZIF socket.

## ATF16V8 and ATF22V10 programming

On 2026-12-10, the operator reported programming various ATF16V8 and ATF22V10 chips with BurnKit on a physical T48, in DIP packages directly in the ZIF socket, and that the operations worked. The exact markings, the JEDEC files, the operations run on each chip, and the firmware were not recorded; the tier data assumes firmware 00.1.39, the tested version. ATF20V8, ATF16LV8, the GAL parts, and the `@package` variants on adapters were not covered and stay Experimental.

## Safety checks in the packaged app

On 2026-12-10, the operator reported that both safety checks work on a physical T48 with the packaged app: with a chip answering another ID in the socket, Erase and Program stopped at the ID check, and a second job submitted while the first held the programmer was refused. The chip in the socket, the selected profile, the operations of the second job, and the firmware were not recorded. Scripted tests cover the same paths: `a_chip_id_mismatch_stops_erase_and_program_before_any_destructive_command` and `a_second_job_is_refused_until_the_first_has_stored_its_result`.

## Pin contact check

On 2026-12-10, the operator reported that the pin contact check works on a physical T48 and that BurnKit shows the pins without contact on the socket diagram. The chips and packages used, which pins were lifted, whether an empty socket or open lever was tried, and the firmware were not recorded.

## Read-only desktop validation

On 2026-11-24, the macOS desktop build connected to the T48 running firmware 00.1.39 with the same SST39SF040 DIP-32 seated directly in the ZIF socket. Read ID reported `0xBFB7`. Read exported 524,288 bytes with CRC-32 `54783345`, matching the earlier full dump byte for byte. Blank Check found programmed data at `0x00000000`.

BurnKit maps the ZIF placement with the vendored MiniPro geometry. Pin 1 occupies ZIF 1 at the USB end and four rows remain open at the lever end. The demo verified that missing contacts highlight the corresponding chip pins and open the diagram. It also verified ID mismatch and preservation of the previous dump after a simulated disconnect. [MiniPro placement rules](https://gitlab.com/arcturus8081/minipro-rs/-/blob/main/ROADMAP.md)

The Desktop `rosco_m68k_odd.rom` matched the first 21,892 bytes of the verified backup. The remaining 502,396 bytes were `0xFF`. With the user's authorization, a separate qualification runner using the vendored library checked the chip ID, contact map, and full backup before erasing. BurnKit then reported the whole code region blank at `0xFF`. The runner restored the original image and verified the entire region. A fresh BurnKit read and export matched the pre-erase backup byte for byte. Erase and restore were performed by the qualification runner. The desktop controls were later tested as described below.


## Program, Erase, and Verify desktop validation

On 2026-11-24, the Apple Silicon macOS debug build connected to a T48 on firmware `00.1.39`. The user confirmed the installed SST39SF040 marking. BurnKit used the base DIP-32 profile directly in the ZIF socket. A fresh 524,288-byte backup matched the earlier full dump before any erase.

- **Verify** compared the chip with a copy of its original image whose last byte was changed. The activity drawer reported `0x0007FFFF`, expected `0xFE`, and observed `0xFF`.
- **Erase** completed and checked the whole code region blank.
- **Program** erased, checked blank, wrote the 524,288-byte test image (`CRC-32 E79AC9FF`), and verified all bytes in 30.6 seconds. A second Program job restored and verified the original image. A fresh Read and export matched the pre-test backup byte for byte (`CRC-32 54783345`).

The desktop demo reported a simulated disconnect as a failed program, preserved the buffers, and did not retry after reconnection. The operator subsequently confirmed that a physical USB interruption during programming passed the interruption and manual-retry checks.


## Milestone 1 smoke test

On 2026-11-28, the operator reported that every ROM step of the [milestone 1](../ROADMAP.md#1-foundation-for-the-full-catalog) smoke test works on a physical T48 with the milestone 1 changes: reading the SST39SF040 and matching the earlier dump, opening a HEX image, comparing, and saving a USB trace. The firmware, commit, build type, dump checksum, and trace file were not recorded.

The operator also reported that the logic IC test works on a 74148. The exact marking, package, and placement, and whether a faulty part was tried, were not recorded. Other logic ICs and auto-find were not covered, so the logic family stays Experimental.
