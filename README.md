# BurnKit

BurnKit is a desktop app for XGecu chip programmers: a modern alternative to XGPro that reads, programs, verifies, and tests chips, with a searchable catalog, a socket placement diagram, and an honest support status for every part. It runs on macOS and is built with Tauri, React, and Rust.

![BurnKit workspace with a chip dump, the chip inspector, and the socket placement](docs/screenshots/workspace.png)

BurnKit uses its own fork of [minipro-core](https://gitlab.com/arcturus8081/minipro-rs) (GPL-3.0-or-later) for programmer access; [the fork's notes](src-tauri/vendor/minipro-core/BURNKIT.md) list what it changes. The [roadmap](ROADMAP.md) lists what is done and what comes next.

## Status

BurnKit is in active development, and only the T48 programmer is supported today. BurnKit drives the programmer through minipro and takes every chip's algorithm, voltages, and pin map from the catalog. The app shows nothing about how well a chip is tested; it only explains why a chip or an operation cannot run. On the first launch it shows a short notice that points here.

![Chip picker with search results and chip type filters](docs/screenshots/chip-picker.png)

**Confirmed on real hardware** (recorded in [`docs/t48-integration.md`](docs/t48-integration.md)): the full cycle on the SST39SF040 (DIP-32) Read, Erase, Program, and Verify on the ATF16V8 and ATF22V10 in DIP, and the SRAM test on the AS6C4008, AS6C62256, and AS6C6264, all on a T48. The logic IC test has been run on a 74148.

**Enabled from the catalog but not yet confirmed:** 8-bit and 16-bit parallel flash, SPI flash, EPROM, and EEPROM, the ATF20V8, the GAL 16V8, 20V8, and 22V10 profiles, PLDs on adapters, the other SRAM tests, and the other logic IC tests. Erase and Program clear the write protection of SPI NOR flash and 28-series EEPROMs first and leave it off. Chips without an electrical erase (most serial EEPROMs, UV EPROMs) are programmed without the erase step and cannot be erased. Microcontrollers in the socket can be read, erased, programmed, and verified, code memory and EEPROM separately, and their fuse words, user IDs, and lock bits read and written by the catalog's word names. Battery-backed or ferroelectric RAM can be read and verified, but not written. For such a chip, start with **Read** and **Read ID**, read twice, and compare the dumps. Keep a backup, and try Erase or Program only on a chip you can afford to lose.

**Not implemented yet:** writes over ICSP to chips without an ID, NAND flash, eMMC, bipolar PROMs, memories over 128 MiB, PLDs other than the 16V8, 20V8, and 22V10, writing other chips with write protection (parallel NOR flash, SPI EEPROMs), and programmers other than the T48. The picker and inspector show the reason for these.

### Reporting a problem

If something does not work, or a chip that is not yet confirmed does work, please [open an issue](https://github.com/solderdemon/BurnKit/issues) with:

- the programmer model and firmware version (shown in the status bar),
- the exact chip marking, package, and adapter if you used one,
- the operation and what happened, including the error text,
- the USB trace of the job: open the activity panel and choose **Save USB trace…**. The trace holds the commands; for chip data it keeps only the length, a checksum, and the first 16 bytes of each block, and the programmer serial number is removed.

A report that a part reads and writes correctly is as useful as a bug report: it is the evidence that moves a family to confirmed.

## Features

- **Chip operations:** Read, Read ID, Blank Check, Erase, Program, and Verify, with a chip ID check before any write (Program can switch it off).
- **Image files:** BIN, Intel HEX, and Motorola S-Record, with address, checksum, and gap validation; JEDEC for PLDs. Open them from the menu or by dropping a file on the window.
- **Hex view and comparison:** image against chip dump, with difference navigation and a byte inspector.
- **Socket guidance:** a placement diagram for the ZIF socket, the required adapter for other packages, and a pin contact check that shows which pins have no contact.
- **Stable reads:** two to five passes compared with each other for old or marginal chips.
- **Diagnostics:** SRAM tests, logic IC tests with per-pin results, identification of unmarked logic ICs, SPI flash autodetect by JEDEC ID, and a programmer self-test.
- **T56 and T76 (Experimental):** the same memory, MCU, and NVRAM families as the T48, once Settings has installed the algorithms from the XGPro installers. Writes need a contact check, which the T56 lacks.
- **Production runs:** pass and fail counts in the Program dialog, start on chip insertion, and a serial number written into each chip, as binary, ASCII, or BCD.
- **Projects:** the chip, its code, EEPROM, or fuse-map images, the Program steps, and the MCU configuration words in one `.burnkit` file, from File › Save Project.
- **History:** every job on the programmer with its result, kept between sessions, filterable, and exportable as CSV; favorite and recent chips lead the chip picker.
- **Languages:** English and Ukrainian.

| Compare an image with a chip dump | Find pins without contact |
| --- | --- |
| ![Comparison with differing bytes highlighted](docs/screenshots/compare.png) | ![Pin contact check on the socket diagram](docs/screenshots/contact-check.png) |

| Test logic ICs | Test the programmer |
| --- | --- |
| ![Logic IC test with failing pins](docs/screenshots/logic-test.png) | ![Programmer self-test results](docs/screenshots/self-test.png) |

The [user guide](docs/user-guide.md) explains each feature in detail. The screenshots come from the hardware-free demo mode.

## Development

Install Rust, Bun, and the platform prerequisites for Tauri 2, then run:

```sh
bun install
bun run start
```

A supported USB programmer is needed for real operations. To try the interface without hardware, run `bun run dev` and open `http://localhost:1420/?demo=1`; the [user guide](docs/user-guide.md#demo-mode) describes the demo scenarios.

To propose a change, fork the repository and open a pull request; see [CONTRIBUTING.md](CONTRIBUTING.md).

### Releases

Push a version tag such as `v0.4.0` to run the [Release workflow](https://github.com/solderdemon/BurnKit/actions/workflows/release.yml). When all builds succeed, the workflow links to a draft in [GitHub Releases](https://github.com/solderdemon/BurnKit/releases). It contains a universal macOS DMG, Debian packages and AppImages for Linux x64 and ARM64, and Windows setup executables for x64 and ARM64. To build installers from a branch, run the workflow manually and download the packages from the run's artifacts.

These packages are for manual testing. Windows builds lack release signing. The macOS app and DMG are signed with a Developer ID, notarized, and stapled when the repository has these Actions secrets; with none of them the build is unsigned:

| Secret | Value |
| --- | --- |
| `APPLE_CERTIFICATE` | The Developer ID Application certificate and key, exported as `.p12` and base64-encoded |
| `APPLE_CERTIFICATE_PASSWORD` | The `.p12` export password |
| `APPLE_SIGNING_IDENTITY` | The certificate name, such as `Developer ID Application: Name (TEAMID)` |
| `APPLE_ID` | The Apple ID of the developer account |
| `APPLE_PASSWORD` | An app-specific password for that Apple ID |
| `APPLE_TEAM_ID` | The team ID |

A signed build also notarizes and staples the DMG, then checks both signatures, the Gatekeeper assessment, and the stapled tickets before it uploads the DMG. The packages do not install USB drivers or Linux device permissions. On Windows, start with the existing XGPro driver. On Linux, the user needs USB access to `a466:0a53`, the ID used by the T48. Follow the [T48 integration record](docs/t48-integration.md) to check the installed application with a programmer.

#### Updates

BurnKit asks on first launch whether to check for updates, and checks the latest published release's `latest.json` at launch when allowed. Updates are signed with a separate key, whose public half is `plugins.updater.pubkey` in [tauri.conf.json](src-tauri/tauri.conf.json). A tagged release fails without these secrets; a manual run builds without update bundles:

| Secret | Value |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | The private key from `bun run tauri signer generate` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password, or empty |

The draft release carries the macOS app tarball, the update manifest `latest.json`, and the installers, which also serve as the Linux and Windows updates. Publishing the draft offers it to installed apps. Losing the private key means installed apps cannot be updated.

## License

BurnKit is licensed under the [GNU General Public License, version 3 or later](LICENSE), as required by the vendored `minipro-core`. [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) lists the license of every bundled Rust crate and npm package; regenerate it with `bun run notices` after a dependency change. Both files ship inside the app bundle.
