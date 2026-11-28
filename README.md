# BurnKit

BurnKit is a desktop app for XGecu chip programmers: a modern alternative to XGPro that reads, programs, verifies, and tests chips, with a searchable catalog, a socket placement diagram, and an honest support status for every part. It runs on macOS and is built with Tauri, React, and Rust.

![BurnKit workspace with a chip dump, the chip inspector, and the socket placement](docs/screenshots/workspace.png)

BurnKit uses [minipro-core](https://github.com/Arcturus808/minipro-rs) (GPL-3.0-or-later) for programmer access. The [roadmap](ROADMAP.md) lists what is done and what comes next.

## Status

BurnKit is in active development, and only the T48 programmer is supported today. BurnKit drives the programmer through minipro and takes every chip's algorithm, voltages, and pin map from the catalog. The app shows nothing about how well a chip is tested; it only explains why a chip or an operation cannot run. On the first launch it shows a short notice that points here.

![Chip picker with search results and chip type filters](docs/screenshots/chip-picker.png)

**Confirmed on real hardware** (recorded in [`docs/t48-integration.md`](docs/t48-integration.md)): the full cycle on the SST39SF040 (DIP-32) and the SRAM test on the AS6C4008, both on a T48. The logic IC test has been run on a 74148.

**Enabled from the catalog but not yet confirmed:** 8-bit and 16-bit parallel flash, SPI flash, EPROM, and EEPROM, the ATF and GAL 16V8, 20V8, and 22V10 profiles, the other SRAM tests, and the other logic IC tests. Microcontrollers and battery-backed or ferroelectric RAM can be read and verified, but not written. For such a chip, start with **Read** and **Read ID**, read twice, and compare the dumps. Keep a backup, and try Erase or Program only on a chip you can afford to lose.

**Not implemented yet:** erasing and programming microcontrollers, in-circuit programming, NAND flash, eMMC, bipolar PROMs, memories over 128 MiB, PLDs other than the 16V8, 20V8, and 22V10, writing chips with write protection or without an electrical erase, and programmers other than the T48. The picker and inspector show the reason for these.

### Reporting a problem

If something does not work, or a chip that is not yet confirmed does work, please [open an issue](https://github.com/solderdemon/BurnKit/issues) with:

- the programmer model and firmware version (shown in the status bar),
- the exact chip marking, package, and adapter if you used one,
- the operation and what happened, including the error text,
- the USB trace of the job: open the activity panel and choose **Save USB trace…**. The trace holds the commands; for chip data it keeps only the length, a checksum, and the first 16 bytes of each block, and the programmer serial number is removed.

A report that a part reads and writes correctly is as useful as a bug report: it is the evidence that moves a family to confirmed.

## Features

- **Chip operations:** Read, Read ID, Blank Check, Erase, Program, and Verify, with a chip ID check before any write (Program can switch it off).
- **Image files:** BIN, Intel HEX, and Motorola S-Record, with address, checksum, and gap validation; JEDEC for PLDs.
- **Hex view and comparison:** image against chip dump, with difference navigation and a byte inspector.
- **Socket guidance:** a placement diagram for the ZIF socket, the required adapter for other packages, and a pin contact check that shows which pins have no contact.
- **Stable reads:** two to five passes compared with each other for old or marginal chips.
- **Diagnostics:** SRAM tests, logic IC tests with per-pin results, identification of unmarked logic ICs, and a programmer self-test.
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
