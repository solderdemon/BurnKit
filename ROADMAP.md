# BurnKit Roadmap

BurnKit is a modern replacement for XGPro: one desktop app that drives every current XGecu programmer, exposes the whole chip catalog, and makes reading, programming, and testing chips fast and hard to get wrong. It starts on macOS and is built to be sold.

The goal is full XGPro coverage with a better workflow. BurnKit does not copy XGPro's layout. It keeps the operation names people already know and adds what XGPro lacks: a searchable catalog, clear socket placement, honest support status for each chip, safe destructive operations, and readable results.

## Where BurnKit stands

BurnKit uses Tauri 2, React, TypeScript, and Rust, with its own fork of `minipro-core` 0.14.1 for programmer access. The fork lives in `src-tauri/vendor/minipro-core`; [its notes](src-tauri/vendor/minipro-core/BURNKIT.md) list every change from upstream. Gaps in the library, such as the T56 contact check, are closed there, not worked around in the app, but each needs hardware captures of the programmer first.

| Area | State |
| --- | --- |
| Programmer | T48 only, detected automatically. Firmware `00.1.39` is the tested version. |
| Chip operations | Read, Read ID, Blank Check, Erase, Program, and Verify for the SST39SF040 DIP-32. Read, Program, Verify, and Erase for the ATF and GAL 16V8, 20V8, and 22V10 profiles, also on adapters; the ATF16V8 and ATF22V10 in DIP have been run on hardware. Read, Erase, Program, and Verify for microcontrollers in the socket, with the code memory and the EEPROM as separate regions, and read-only operations for nonvolatile RAM. On the T48, 8-bit and 16-bit memories in 19 protocol families (parallel and SPI flash, EPROM, EEPROM) are enabled by a family default: read-only operations everywhere, Program where the chip has no write protection other than that of parallel EEPROMs and SPI NOR flash, and a pin contact map, Erase only where it also has an electrical erase, all behind the same confirmation as every other write. None of these has been run on hardware. |
| Diagnostics | SRAM tests for 18 parts. The AS6C4008-55PCN, AS6C62256-55PCN, and AS6C6264-55PCN are validated on hardware; the others are pending. Logic IC tests for 319 logic part names on the T48 are Experimental, 38 of them from [generated profiles](tools/logic-profiles) that add to or correct the vendored catalog, with per-vector and per-pin results and auto-find for unmarked parts; only the 74148 has been run on hardware. A Diagnostics dialog, opened from the status bar without selecting a chip, shows the connected programmer and runs the T48 self-test with an empty socket, reporting each test and pin driver; it has not been run on hardware. |
| Files | BIN, Intel HEX, and S-Record open and save, with an address and gap preview, and JEDEC for PLDs. |
| Workspace | Chip picker with type filters, hex view with byte selection, image-versus-dump comparison, byte inspector, chip inspector, socket placement diagram, adapter guidance, activity panel, and a hardware-free demo mode. |
| Packaging | An unsigned Apple Silicon DMG builds and runs. The release workflow signs and notarizes it once the Apple secrets are set; no signed build has run yet. |

See the [T48 integration record](docs/t48-integration.md) and the [macOS qualification record](docs/macos-release-qualification.md) for the hardware evidence.

### What the library already provides

Most of the remaining XGPro coverage is exposure and qualification work, because `minipro-core` already implements it:

- Protocols for the T48, T56, T76, TL866II+, and TL866A/CS.
- A catalog of about 32,500 device names for the T56 and T76 and about 29,700 for the T48, grouped into 53 protocol families. It covers memories, NAND, MCUs, eMMC, SRAM, PLDs, and VGA/HDMI EDID parts, plus 261 logic ICs.
- Intel HEX, S-Record, and JEDEC file formats.
- MCU fuses and lock bits, SPI status registers, SPI autodetect, ICSP wiring tables, stable reads, pin contact checks, logic IC tests with auto-find, programmer self-test, firmware update, and batch writing with serial numbers.
- NAND bad-block handling and eMMC access on the T76.
- Extraction of the T56 and T76 FPGA algorithm files from the official XGPro installers.

### What limits BurnKit today

- The programmer model now comes from the connected device, but every chip operation stays disabled off the T48 until that model is qualified.
- The [support tier data](src-tauri/src/support/tiers.json) enables the SST39SF040, the ATF and GAL profiles, and the SRAM tests by explicit rules, and T48 memories, microcontrollers (code memory, EEPROM, and configuration words), and nonvolatile RAM (read-only) by a protocol-family default that no hardware run has confirmed. Logic ICs are Experimental on the T48 for their test only. In-circuit-only entries follow the tier of their family over ICSP; NAND, eMMC, bipolar PROMs, other PLDs, SRAM outside the test profiles, and memories over 128 MiB stay Unavailable, each with a reason.
- BurnKit clears the write protection of parallel EEPROMs with an electrical erase (28C family) and of SPI NOR flash (block protection bits in the status register) before Erase and Program and leaves it off; neither has been run on hardware. It cannot clear or set any other write protection, so the other chips that the catalog marks as protected (parallel NOR flash, SPI EEPROMs such as the AT25F512) are read-only. Chips without an electrical erase (most serial EEPROMs, UV EPROMs) are programmed without the erase step, which the backend refuses for them; they cannot be erased. None of this has been run on hardware.
- Chips that need an adapter show the package and the adapter to use. Where the catalog drives the package exactly like the part's DIP version (same algorithm, pin contact map, and pin count), the adapter's DIP side is drawn where that DIP sits, for chips with an enabled operation; about 5,200 of the 21,000 T48 adapter entries have such a DIP version. Elsewhere (most TSOP, every BGA and QFP, parts without a DIP version) no placement is drawn, because the catalog does not determine it, and 319 entries have package names BurnKit does not classify. The catalog's adapter codes are shown as numbers: nothing in the repository says which adapter a code names.
- No T56 or T76 hardware is available, so neither model has been run.
- Jobs can run against a scripted fake programmer in tests, but its responses come from reading the protocol code, not from hardware captures.
- BurnKit does not update programmer firmware, and its self-test runs on the T48 only.
- The milestone 1 changes have passed the [milestone 1 smoke test](docs/t48-integration.md#milestone-1-smoke-test) on a T48 and a logic test of one part. The programmer self-test, logic auto-find, and the packaged app have no hardware record.

## Principles

1. **Hardware evidence decides what is "Verified".** A chip family is Verified only after a real chip passes the full cycle on a real programmer, with the model, firmware, part, package, and adapter recorded.
2. **Qualify by protocol family.** One protocol covers hundreds of parts. Validate one or two representative chips per family and package, then mark the family.
3. **Explain what cannot run, and publish the rest.** The interface shows only why a chip or an operation is unavailable, next to the disabled control. The tier data decides what can run; what has been confirmed on hardware and what has not lives in the README, and later in a public support-status page generated from that data. A one-time notice on the first launch points there. Every write needs an explicit confirmation.
4. **Never guess with voltages.** Programming voltage, pin mapping, and adapter come only from the catalog entry. A chip ID mismatch blocks writing.
5. **Do not ship Xgecu's proprietary files.** Algorithm files and firmware are fetched from the official installer on the user's machine.
6. **Keep hardware-free tests honest.** Emulation proves that BurnKit sends the right commands. It does not prove that a chip was programmed.

## Milestones

Each milestone ends in a usable build. Later milestones depend on milestone 1; milestones 4 and 5 also need the hardware listed below.

### 1. Foundation for the full catalog

- [x] Replace the T48 constants with a model profile taken from the connected programmer: socket size, catalog section, and capabilities. Algorithm requirements follow in milestones 4 and 5.
- [x] Replace the named-chip allowlist with support tiers keyed by programmer model, protocol family, and package. Record the evidence for each Verified entry in one data file.
- [x] Explain in the chip picker, the inspector, and the disabled actions why a chip or an operation cannot run, and describe the support status in the README instead of in the app, with a one-time notice on the first launch.
- [x] Add a transport seam to the vendored USB layer so jobs can run against a scripted fake programmer.
- [x] Record the command stream of every job in a form that can be saved, replayed in tests, and attached to a bug report.
- [x] Run `bun run check` and the Rust tests in CI on every change.
- [x] Smoke-test the milestone on a physical T48 before building further: read the SST39SF040 and match the earlier dump, open a HEX image, compare, and save a USB trace. Reported by the operator on 2026-11-28; see the [record](docs/t48-integration.md#milestone-1-smoke-test).

### 2. T48 release: the sellable base

- [x] Add SPI autodetect for 8-pin and 16-pin chips, from the SPI filter of the chip picker, behind a confirmation that the chip is SPI flash, listing the catalog parts with the JEDEC ID read, with scripted tests.
- [ ] Qualify SPI NOR flash (25-series) in SOIC-8 and DIP-8 with an adapter, including SPI autodetect on a physical T48. In: Erase and Program clear the block protection with the programmer's unprotect command first, once, and leave it off, as the library does on the W25X20CL; on the T76 the transaction restarts after it. Covered by scripted tests. Pending: a full cycle on a physical T48, with a chip whose protection bits are set.
- [ ] Qualify I²C (24-series), Microwire (93-series), and SPI (25/95-series) EEPROMs. In: Program without the erase step for those without an electrical erase, with scripted tests. Pending: a full cycle on a physical T48 per protocol.
- [ ] Qualify 27-series EPROMs, 28-series EEPROMs, and the remaining parallel NOR families. In: UV EPROMs and 28-series parts without an electrical erase are programmed without the erase step, with scripted tests. Pending: a full cycle on a physical T48 per family.
- [x] Open and save Intel HEX and S-Record, with address and checksum validation and a preview of offsets and gaps.
- [ ] Add stable reads. The code and scripted tests are in; confirmation on a physical T48 is pending.
- [x] Add image-versus-dump comparison with difference navigation, and a byte inspector.
- [x] Enable the pin contact check wherever the T48 supports it, and show the failing pins on the socket diagram. Covered by scripted tests; reported on a physical T48 by the operator on 2026-12-10; see the [record](docs/t48-integration.md#pin-contact-check).
- [x] Validate the SRAM tests on the AS6C62256-55PCN and AS6C6264-55PCN. Reported by the operator on 2026-12-09; see the [record](docs/t48-integration.md#sram-test-on-the-as6c62256-and-as6c6264).
- [x] Record a hardware validation of the ATF PLD profiles, which are enabled without one. ATF16V8 and ATF22V10 in DIP reported by the operator on 2026-12-10; see the [record](docs/t48-integration.md#atf16v8-and-atf22v10-programming).
- [x] Close the open safety checks: a physical chip ID mismatch and a second simultaneous job must both be rejected before any destructive phase. Scripted tests cover both; reported on a physical T48 with the packaged app by the operator on 2026-12-10; see the [record](docs/t48-integration.md#safety-checks-in-the-packaged-app).
- [ ] Sign, notarize, and staple the macOS build, then repeat the full cycle from a fresh download. In: the release workflow signs the app and DMG, notarizes and staples both, and checks them with Gatekeeper when the six Apple secrets are set. Pending: a Developer ID certificate, a signed run, and the full cycle from a fresh download.
- [ ] Settle licensing and notices (see [Selling BurnKit](#selling-burnkit)). In: BurnKit is GPL-3.0-or-later, and generated third-party notices for every bundled Rust crate and npm package ship in the app, checked in CI. Pending: the legal review of the catalog data and the notices.

### 3. Full T48 catalog

- [ ] Open the whole T48 catalog as Experimental: read-only operations by default, destructive operations behind confirmation. In: 8-bit and 16-bit memories in 19 protocol families are Experimental by a family default, with Erase and Program behind the destructive confirmation that the backend enforces, and adapter packages named instead of drawn. Pending: writing write-protected chips, memories over 128 MiB, and the excluded device types, which have their own items.
- [x] MCU code memory and EEPROM: socket MCUs are Experimental by a family default, with Erase and Program behind the contact check and the destructive confirmation. Read, Verify, and Program act on the code memory or the EEPROM, chosen in the buffer toolbar; the EEPROM is written without an erase, which the backend enforces; Erase warns that it clears the whole MCU. Covered by scripted tests.
- [x] MCU fuses, configuration words, lock bits, and user IDs, by the catalog's word names (`lfuse`, `hfuse`, `efuse`, `lock`, PIC `word1`…, `user_idN`), with the mask and factory value, showing observed values beside proposed changes. Read Config and Write Config run behind the contact and ID checks; a failed or short read is an error, never erased values. A write is refused when the chip no longer holds the values shown, and reads back each word, reporting any that did not take. Words that can disable programming access (lock bits, AVR `hfuse` and clock `lfuse`, PIC words, AT89/AT90 fuses) need a second confirmation, which the backend enforces. Covered by scripted tests.
- [x] Name the bits inside each MCU configuration word (RSTDISBL, SPIEN, CKSEL, CP, MCLRE…) per part, and judge the risk of a change per bit instead of per word. The catalog has only word names, so this needs a per-family bit table checked against datasheets. In: AVR fuse bits for 105 T48 part names (and the USB AVRs of the T56 and T76 catalogs), from the avr-libc header of each part or of its speed or voltage grade, or, for parts without one, from avrdude's configuration tables generated from the Microchip ATDF files, in [one data file](src-tauri/src/mcu_config/avr_fuse_bits.json); a write needs the second confirmation only for RSTDISBL, SPIEN, DWEN, clock-source bits, or a bit the table does not name; single bits toggle in Config. PIC fields for 342 catalog part names, generated by [`tools/pic-config-bits`](tools/pic-config-bits/generate.ts) from the gputils 1.5.2 configuration tables into [a data file](src-tauri/src/mcu_config/pic_config_bits.json): code, data, and write protection count as lock bits, MCLRE, LVP, and MODE as programming access, the oscillator as clock source. 8051 fuses of the AT89S8252 and AT89S8253 (and their LS grades) from their Atmel datasheets, in [a data file](src-tauri/src/mcu_config/at89_fuse_bits.json): the serial programming fuse counts as programming access, x2 mode and the clock selection as clock source. Left unnamed, keeping the risk of the whole word: the AT90S2333, AT90S4414, AT90S4433, AT90S4434, AT90S8515, and AT90S8535 (and their LS grades), whose catalog fuse masks disagree with avrdude; the AT89S53 and AT89LS53, for want of a datasheet; and the PIC18F46K22, whose only catalog entry with words, the in-circuit one, carries the PIC18F66J90's configuration layout.
- [ ] Qualify MCUs on a physical T48: a full cycle of the code memory and the EEPROM, and a read and write of a non-risky configuration word, per MCU family (AVR, PIC, 8051).
- [ ] ICSP mode with a wiring diagram for each device class. In: the inspector shows the ICSP wiring of every catalog entry that allows in-circuit programming, from the library's tables for the connected model, which come from the Xgpro wiring images: header pin, signal, and chip pin or signal, with the class notes. On the T48 that covers about 11,600 entries (SPI and Microwire and I²C EEPROMs, SPI NOR and NAND, AVR, AT89S, PIC, and KB90 controllers); chip pin numbers are shown only for the 8-pin classes in 8-pin packages. eMMC has no T48 table. Jobs run over ICSP where the chip has wiring: the inspector chooses the socket or ICSP for entries that allow both, and in-circuit-only entries run over ICSP only; the target is powered from the programmer only when that is switched on, for each chip. Without a contact check, a write over ICSP stands on the chip ID: Program, Erase, and Write Config need a chip with an ID, read and matched before writing, and chips without one (most I²C and Microwire EEPROMs) are read-only there. Shown on a scripted T48: the ICSP byte of the transaction with and without target power, no pin detect, the ID read before an erase, and a wrong ID stopping the erase. Pending: a job and the wiring checked on hardware.
- [ ] PLD and GAL parts beyond the ATF profiles.
- [x] Logic IC test with per-vector and per-pin results, and auto-find for unmarked parts. The logic test ran on a physical T48 with a 74148; the other parts and auto-find are pending there.
- [ ] Adapter guidance: show the required adapter and the placement on it for every package. In: every T48 entry is classified as a direct DIP or a package family (or an explicit unknown bucket of 319), with the adapter to use; the placement is drawn where the catalog ties the package to a DIP version of the part. Pending: placement for packages without such a DIP version (TSOP-32 and larger, BGA, QFP, many leadless parts), the meaning of the catalog's adapter codes, and a check of the drawn adapter placements on hardware.
- [ ] Programmer self-test and firmware update in a Diagnostics area. In: the T48 self-test in a Diagnostics dialog, behind an empty-socket confirmation that the backend enforces, with results per test and pin driver, failing ZIF pins on the socket diagram, and scripted tests; confirmation on a physical T48 is pending. Firmware update is deliberately not started: a fault there can leave the only programmer unusable, so it waits for hardware to test on.

### 4. T56

- [ ] Add a first-run step that fetches the T56 algorithm files from the official XGPro installer, verifies them, and stores them in the user's data folder. In: Settings downloads the XGPro installers (or takes them from files), checks them against the library's pinned SHA-256 hashes, and writes `algorithm.xml` to the library's per-user data folder, which the minipro CLI shares; a T56 or T76 job without it is refused with a pointer to Settings. Pending: a real download and a first job on a physical T56.
- [ ] Add the 56-pin socket to the placement diagram and the T56 model profile. In: the T56 has a 48-pin socket with the lever at the top, which the diagram draws, and the T56 opens the same memory, MCU, and NVRAM families as the T48 as Experimental. Its writes stay off: the library has no T56 contact check, and a write needs one. Pending: a physical T56.
- [ ] Qualify the families already Verified on the T48, then NAND flash in TSOP-48.
- [ ] Add NAND handling to the workspace: spare area, bad-block table, and skip policy.

### 5. T76

- [ ] Add the T76 algorithm setup and model profile, including 1.8 V parts. In: the same algorithm setup and Experimental families as the T56; writes are on where the library runs the T76 contact check for the chip. Pending: a physical T76, and the 1.8 V parts.
- [ ] Qualify the families Verified on the T56.
- [ ] eMMC: partition selection (user area, boot 1, boot 2, RPMB), capacity display, and ISP wiring guidance.
- [ ] Large images: stream NAND and eMMC data to disk rather than holding them in memory, and raise the 128 MiB image limit.
- [ ] VGA and HDMI EDID read and write.

### 6. Production workflow

- [x] Projects: save the chip, image, regions, fuses, and operation sequence together and reopen them in one step. A `.burnkit` file holds the chip, the last image of each of its regions with its CRC-32, the steps of Program, and the configuration words to write, which reopen as proposals behind the usual read and confirmation. File › Open Project and Save Project; covered by scripted tests, not yet run in the packaged app.
- [x] Batch mode with pass and fail counts, automatic start on chip insertion where the model supports it, and serial-number injection. The Program dialog counts the chips that passed and failed in a row, by the rule of the statistics, and can write a serial number into each chip's image (binary in 1, 2, 4, or 8 bytes, or decimal ASCII or BCD, with an optional XOR or CRC-8), which the verification checks and which moves on only after a pass. Start on insertion polls the pin contact check between jobs, outside the history and the USB trace, and starts Program once the socket was empty and then every pin had contact twice in a row; it is offered where the model checks the chip's contacts. Covered by scripted tests; start on insertion was run on a physical T48, reported by the operator on 2026-12-10.
- [x] Recent chips, favorites, drag and drop for images, and a full operation history with exportable logs. The history keeps the last 10,000 jobs in `history.jsonl` in the app data folder, from the same point as the statistics, and exports them as CSV from the activity panel.
- [ ] Chip health check and multi-read comparison for failing parts.

### 7. More platforms and programmers

- [ ] Windows: driver compatibility with XGPro's driver, installer, and code signing.
- [ ] Linux: USB permissions through udev rules, AppImage and package builds.
- [ ] TL866II+ as a model profile, then TL866A/CS.

## Low-priority ideas

- [ ] Add a small personal stats view based on operation history. Show all-time totals for chip programming and testing, counts by chip model, and the user's most frequently used chips. Keep it a quick look back at what they've worked with.
- [ ] More interface languages beyond English and Ukrainian, in this order: German, Polish, Spanish, Brazilian Portuguese, Japanese, Simplified Chinese, French, Italian. Add a language only with a translator who keeps it complete; take translations through Weblate or Crowdin rather than by hand. Spanish and Portuguese gain most once the Windows build exists. Keep error texts copyable in English for bug reports.

## Qualification matrix

A family moves to Verified per programmer model after one full cycle (read, export, blank check, erase, program, verify against a known image) on a real chip. Record each result in `docs/`.

| Family | Catalog entries (T76 section) | T48 | T56 | T76 |
| --- | --- | --- | --- | --- |
| Parallel NOR flash | part of 9,616 memories | SST39SF040 verified | — | — |
| SPI NOR flash | part of 9,616 memories | pending | — | — |
| Serial EEPROM (I²C, Microwire, SPI) | part of 9,616 memories | pending | — | — |
| EPROM and parallel EEPROM | part of 9,616 memories | pending | — | — |
| MCU | 1,064 | pending | — | — |
| PLD and GAL | 37 | ATF16V8, ATF22V10 DIP verified; others Experimental | — | — |
| SRAM test | 117 | AS6C4008, AS6C62256, AS6C6264 verified | — | — |
| Logic IC test | 319 | Experimental, 74148 run, others pending | — | — |
| NAND flash | 2,167 | check model support first | — | — |
| eMMC | 431 | check model support first | check model support first | — |
| VGA/HDMI EDID | 30 | pending | — | — |

Split a row by protocol family as soon as work on it starts; the catalog has 53 families in total.

## Development without hardware

The T56 and T76 are not yet on the bench. Until they are, use these, in order of value:

1. **Scripted fake programmer** (milestone 1). Exercises model detection, the job lifecycle, progress, errors, and USB loss for every model.
2. **Trace replay.** Replay recorded command streams from real sessions as regression tests. Beta testers with a T56 or T76 can supply traces from BurnKit's own log.
3. **Differential traces against XGPro.** Capture the USB traffic XGPro produces for a chip and operation, and compare it with BurnKit's command stream for the same job.

None of these replaces a chip in a socket. The firmware and FPGA behavior of the programmers cannot be emulated, and electrical faults only appear on hardware. A model stays Experimental until someone runs it on a real programmer.

## Hardware to acquire

- A T56 and a T76, before milestones 4 and 5 can close.
- Adapters: SOIC-8 clip and socket, TSOP-48, PLCC-32 and PLCC-44, and the eMMC BGA adapters for the T76.
- Two or more spare chips per family in the matrix, with a known reference image for each.

## Selling BurnKit

- **License.** `minipro-core` is GPL-3.0-or-later, so BurnKit must be distributed under a compatible license with its source available. Selling signed builds, updates, and support is compatible with that. A closed-source BurnKit would require replacing the library.
- **Catalog data.** `infoic.xml` carries a GPL header and names XGPro as its source; `logicic.xml` has no license header. The configuration bit names are derived from avr-libc device headers (modified BSD license), avrdude's configuration tables (GPL-2.0-or-later), and gputils configuration tables (GPL-2.0-or-later). Get the redistribution terms reviewed before the first paid release.
- **Algorithm files and firmware.** These belong to Xgecu. BurnKit fetches them on the user's machine and does not bundle them.
- **Before the first sale:** legal review of the points above, complete third-party notices for the exact build, a public support-status page generated from the tier data, and a way for users to send a job log with a bug report.

## Working rules

Take one checkbox at a time and state its acceptance criteria before starting. Run `bun run check` and the relevant Rust tests for every change. Record each hardware result with the programmer model, firmware, part, package, adapter, and outcome, and list any case still pending. Never mark a family Verified from a fake-programmer or trace test.
