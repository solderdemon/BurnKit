# BurnKit Product and Implementation Roadmap

BurnKit is a macOS-first desktop app for XGecu chip programmers. Start with one T48 over USB and a small, hardware-tested set of SPI NOR flash and EEPROM chips in ZIF adapters. The first release lets someone select the exact chip, read and save its contents, load an image, program the chip, and verify the result in a single window. Use XGPro as a reference for operation names and workflow. Give BurnKit its own layout, controls, and visual identity. [XGPro user guide, sections 4.9–4.10](https://probots.co.in/technical_data/XGecu%20T48%20Universal%20Programmer__Guide.pdf)

## Starting point

BurnKit already uses Tauri 2, React, TypeScript, and Rust. `check_programmer` opens and closes the first supported USB programmer. The lockfile resolves `minipro-core` 0.14.1. The crate is an open-source implementation of model-specific XGecu protocols. The T48 is XGecu hardware, and support for a particular operation depends on the model, firmware, chip, adapter, and available resources. Upstream `minipro-rs` also has a desktop GUI that can serve as a reference for library integration. [XGecu hardware overview](https://xgecu.myshopify.com/) · [MiniPro Rust project](https://github.com/Arcturus808/minipro-rs)

The locked crate exposes chip lookup, buffer reads, writes, verification, and diagnostics. Its default `bundled-db` feature embeds `infoic.xml` and `logicic.xml` as fallbacks. Keep optional model-specific algorithm files separate from catalog availability. Before a public binary release, settle BurnKit's distribution terms for the GPL-3.0-or-later dependency and check the provenance and redistribution terms of bundled data, vendor algorithms, and firmware. [Published crate](https://docs.rs/crate/minipro-core/latest) · [Upstream license](https://github.com/Arcturus808/minipro-rs/blob/main/LICENSE)

## Desktop workspace

| Area | What belongs there |
| --- | --- |
| macOS menu bar | File, Edit, Device, Window, and Help. Use native Open and Save dialogs and standard shortcuts such as `⌘O`, `⌘S`, and `⌘F`. |
| Toolbar | Chip picker followed by grouped actions. `Read`, `Verify`, and `Program` stay visible. `Read ID`, `Blank Check`, `Erase`, and diagnostics live in a secondary menu. Keep `Program` labeled and give `Erase` its own confirmation. |
| Buffer workspace | A dense, scrollable hex table with address, bytes, and ASCII. Above it, show the source, size, and active memory region. Start with one region and add Flash, EEPROM, and Config tabs when they represent actual regions for the chip. |
| Chip inspector | Exact part and package, capacity, detected versus expected ID when available, connection method, and verified socket placement. Display pin 1 and the required adapter where the mapping is known. Let the inspector collapse so the buffer gets the full width. |
| Status and activity | Persistent programmer model and firmware, connection state, and current job. An expandable drawer shows phase, progress, elapsed time, and a copyable result or error. |

Use system light and dark appearances, a compact toolbar with text labels, and a monospace font for bytes and addresses. Keep focus visible and make the chip picker, hex search, and operation sheets usable from the keyboard. Give disabled actions a reason in the interface, such as `No image loaded`, `T48 disconnected`, or `Unsupported in ICSP mode`.

Prioritize conveniences that shorten repair workflows. Add recent chips and drag-and-drop for images after the first read/save flow works. Keep the loaded image and the latest chip dump available independently so the user can switch between them, compare changed addresses, and export a backup. Add a byte inspector showing binary and hex for the current selection. Treat named fuse fields and lock bits as a separate configuration workflow.

## Chip operations

| Operation | First-release behavior | Follow-up |
| --- | --- | --- |
| Select chip | Search the T48 catalog by part number. Show package, manufacturer, and memory size. Use the exact catalog entry and package for the job. | Favorites, filters, and SPI JEDEC detection that suggests matching entries for user confirmation. |
| Read ID | Show expected and observed ID where supported. A mismatch blocks write and erase. For a chip with no electronic ID, state that it cannot be checked and require package and placement confirmation before writing. | Show masks and candidate matches where the backend provides them. |
| Read | Read a complete supported memory region into a new buffer. Publish the dump only on success and offer `Save As…`. | Repeat reads for unstable parts and add additional regions or ranges where verified. |
| Open and save image | Support raw BIN. Show size, checksum, and source. Reject empty data and images larger than the region before any hardware write. Pad a shorter image with `0xFF` to the full region for Program and Verify, as XGPro does. | Intel HEX with checksum and address validation, then S-Record and JEDEC for applicable parts. Preview how sparse regions and offsets will be handled. |
| Verify | Compare the chip region to the selected image. Show the first mismatch with address and expected and actual bytes if provided by the backend. | Full dump comparison with next and previous difference navigation. |
| Blank Check | Use the part's supported check and blank value. Report blank, non-blank, or an operation error. | Detailed mismatch locations where supported. |
| Program and Erase | Show target, region, image, and whether erase is part of the job. Use the validated sequence for the part, with mandatory post-write verification. Offer standalone erase only for parts that support it. | Reusable operation presets, then sequential batch mode with pass/fail counts and optional serial-number injection. |

Treat pin contact, logic IC testing, SRAM testing, and programmer self-test as distinct operations. Enable contact checks where the crate supports the selected configuration. Add logic IC test results by vector and pin once a known part passes on the T48. Label SRAM tests that write patterns as destructive to existing memory. Put programmer self-test in Diagnostics and require the operator to remove the chip and disconnect ICSP wiring first. [XGPro user guide, sections 4.5–4.6](https://probots.co.in/technical_data/XGecu%20T48%20Universal%20Programmer__Guide.pdf) · [MiniPro Rust operation coverage](https://github.com/Arcturus808/minipro-rs)

Add MCU Flash and EEPROM regions before editable config, fuses, user IDs, or lock bits. Present observed values alongside proposed changes and show the programming polarity for named bits. Require explicit confirmation before applying configuration that can disable programming access. Put PLD/JEDEC, NAND bad-block and spare-area handling, eMMC partitions, firmware updates, and additional programmer models after the core release. Validate each against the locked crate and real hardware before exposing write controls.

## Backend contracts and job lifecycle

- Keep MiniPro calls, USB selection, capability decisions, and transaction lifetime in Rust. React renders typed commands and responses. Connect by reading the model and firmware from the handle. The locked `MiniproHandle::open()` selects the first supported programmer, so the initial release targets a single attached programmer and checks the reported model before each hardware job.
- Start with commands for programmer status, catalog search and detail, buffer metadata and byte ranges, and starting and querying a job. Give progress events a job ID, phase, and optional bytes done and total. Return typed terminal results for success, verification mismatch, and operation error. Reuse `DatabasePaths`, model-filtered catalog lookup, and the crate's in-memory read, write, and verify helpers.
- Build a capability record from the detected model, exact chip entry, connection method, resource availability, and the parts validated for the release. Use the same record to explain action availability in React and recheck it in Rust. Keep chip catalog presence independent of the release's tested operation matrix.
- Run one hardware job at a time on a blocking worker. Capture the target, region, and image revision at submission. Acquire and release the programmer through a common transaction path. Check cleanup after both successful and failed operations, including a partially started transaction, and invalidate the session if cleanup fails. A connection check may run on an invalid session; opening and interrogating a fresh handle after reconnecting revalidates it. Connection polling must share the same hardware ownership rules.
- Define phases for preflight, erase when applicable, transfer, verification, and cleanup. MiniPro progress callbacks report counts. Only offer cancellation at boundaries the implementation can exit safely. On USB loss during erase or program, report that the target contents may have changed, preserve the source image, and require a fresh connection and preflight before manual retry.
- Keep binary images in Rust and give React bounded ranges for the virtualized hex view. Track source, chip and region association, size, checksum, and revision. Use distinct buffers for a loaded image and a completed chip read. Revalidate the selected buffer against any new target before programming.
- Implement a fake backend for UI development and tests, with explicit simulated status and scripted success, mismatch, and disconnect. Keep platform specifics near USB access, filesystem paths, dialogs, shortcuts, and packaging so the workflow can be reused on Linux and Windows.

## Agent work packages

- [x] **1. T48 integration spike**

    Inspect the locked crate and establish typed connection, catalog, capability, and job contracts. On macOS, detect the actual T48, resolve an exact test part, and read one known chip with clean transaction teardown. Record programmer firmware, chip, package, adapter, and result. The [integration record](docs/t48-integration.md) documents an SST39SF040 read and the reference range verified; full-image verification and write qualification remain open.

- [x] **2. Workspace and chip picker** (depends on the contracts from task 1)

    Build the toolbar, search, inspector, status, and activity drawer in React. Use fake responses to exercise disconnected, ready, running, and failed states. Verify keyboard flow and light and dark appearance. The desktop workspace uses the T48 catalog. The browser demo verified the four states, keyboard selection and focus restoration, and both appearances at the default window size.

- [x] **3. Buffer and file lifecycle** (depends on the contracts from task 1)

    Rust owns the BIN image and chip dump buffers. The desktop app opened and saved the 512 KiB SST39SF040 dump byte for byte. The demo exercised switching buffers and preserving the last dump after a simulated disconnect. Rust tests cover separate buffer revisions and rejection of an image that does not fit the selected chip. Task 4 added completed hardware reads to the dump buffer.

- [x] **4. Read, ID, and Blank Check** (depends on tasks 1–3)

    Read, Read ID, and Blank Check are wired for the SST39SF040 DIP-32 on the T48. The macOS app reproduced the earlier 512 KiB dump byte for byte, matched ID `0xBFB7`, and distinguished a programmed chip from the same chip after erase. A full readback confirmed the original ODD firmware was restored. The demo verified wrong-ID and missing-contact placement guidance and preservation of the last dump after a simulated disconnect. See the [hardware record](docs/t48-integration.md).

- [x] **5. Program, Erase, and Verify** (depends on task 4)

    Add the operation sheets and run the approved sequence on spare chips. Verify the entire selected region. Prove that an intentional mismatch appears in the UI and that an interrupted job cannot report success or retry on its own. The macOS desktop app passed Erase, Program, and full-region Verify on the base SST39SF040 DIP-32 profile on the T48. It reported an intentional mismatch at the last byte and restored the original firmware byte for byte. The demo passed the interruption and manual-retry checks. The operator confirmed that the physical USB interruption test passed. See the [hardware record](docs/t48-integration.md#program-erase-and-verify-desktop-validation).

- [ ] **6. macOS release qualification** (depends on task 5)

    Run the hardware matrix on Apple Silicon, exercise installation and USB reconnection from the packaged app, and prepare the signing, notarization, and dependency notices for distribution. Validate Intel builds if they become a release target.

- [ ] **7. Diagnostics and workflow extensions** (depends on task 5)

    Add and validate logic IC tests, SRAM tests, programmer self-test, image comparison, stable reads, MCU configuration, and batch workflows as separate changes.

    - [ ] Add `Diagnostics → SRAM Test` using `minipro_core::operations::sram_test`. Validate the AS6C4008-55PCN (DIP-32, 512 KiB) on a physical T48 with the `Standard SRAM → 628512` profile. Keep the chip powered in one transaction for all five write and verify passes. Show progress, the first mismatch per failing pattern, and a distinct result for programmer or USB errors. Tell the user before starting that the test overwrites SRAM. Mark this part supported after recording a 5/5 run on a known-good chip. [Alliance Memory part details](https://www.alliancememory.com/as6c4008/) · [MiniPro Rust hardware validation plan](https://gitlab.com/arcturus8081/minipro-rs/-/blob/main/ROADMAP.md)

- [ ] **8. Linux, Windows, and more programmers** (depends on task 6)

    Qualify USB permissions on Linux and driver compatibility on Windows before shipping installers. Then add TL866 variants, T56, and T76 as individually tested model profiles, including any algorithm-resource setup.

Once task 1 establishes the interfaces, tasks 2 and 3 can proceed independently. Give each agent one numbered task and its acceptance criteria. Ask it to report the checks run and record any hardware cases still pending. Keep interface changes coordinated through the shared contract before integrating parallel work. Run the repository's `bun run check` and the relevant Rust tests for implementation changes.

## First release acceptance

- [ ] On a physical T48 with the required adapter, record supported operations for an exact SPI NOR part and complete the applicable read, export, blank check, write, and verify cycle with a known reference image.
- [ ] On the same T48 with the required adapter, record supported operations for an exact EEPROM part and complete the applicable cycle with a known reference image.
- [ ] Confirm that an incorrect image size is rejected before a destructive phase.
- [ ] Confirm that a chip ID mismatch on a part with electronic ID support is rejected before a destructive phase.
- [ ] Confirm that a second simultaneous job is rejected before a destructive phase.
- [ ] Disconnect during a read and confirm that the previous complete buffer survives.
- [x] Interrupt programming on a spare chip and confirm that reconnecting does not resume the job.
- [ ] Complete the same workflow from the packaged app on the supported macOS architecture.
