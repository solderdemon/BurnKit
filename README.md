# BurnKit

BurnKit is a desktop app for XGecu chip programmers: a modern alternative to XGPro that reads, programs, verifies, and tests chips, with a searchable catalog, a socket placement diagram, and an honest support status for every part. It runs on macOS and is built with Tauri, React, and Rust.

![BurnKit workspace with a chip dump, the chip inspector, and the socket placement](docs/screenshots/workspace.png)

BurnKit uses [minipro-core](https://github.com/Arcturus808/minipro-rs) (GPL-3.0-or-later) for programmer access. The [roadmap](ROADMAP.md) lists what is done and what comes next.

## Status: most chips are experimental

BurnKit is in active development, and only the T48 programmer is supported today. Every chip in the picker carries one of three tiers:

| Tier | Meaning |
| --- | --- |
| **Verified** | A real chip passed the full cycle on a real T48, and the result is recorded in [`docs/`](docs/t48-integration.md). Today that is the SST39SF040 (DIP-32) and the AS6C4008 SRAM test. |
| **Experimental** | Enabled from the chip catalog for its protocol family, but nobody has run this part in BurnKit yet. This covers most 8-bit memories (parallel and SPI flash, EPROM, EEPROM), the ATF PLD profiles, two SRAM tests, and the logic IC tests. Erase and Program ask you to acknowledge the risk first. |
| **Unavailable** | Listed, with the reason shown. Microcontrollers, NAND, eMMC, 16-bit memories, and other PLDs are not supported yet. |

![Chip picker showing the Verified and Experimental tiers](docs/screenshots/chip-picker.png)

Experimental parts need testing on real hardware, and that is where you can help. Start with **Read** and **Read ID**, read twice, and compare the dumps. Try Erase or Program only on a chip you can afford to lose.

### Reporting a problem

If something does not work, or an experimental chip does work, please [open an issue](https://github.com/ra334/BurnKit/issues) with:

- the programmer model and firmware version (shown in the status bar),
- the exact chip marking, package, and adapter if you used one,
- the operation and what happened, including the error text,
- the USB trace of the job: open the activity panel and choose **Save USB trace…**. The trace holds the commands; for chip data it keeps only the length, a checksum, and the first 16 bytes of each block, and the programmer serial number is removed.

A report that a part reads and writes correctly is as useful as a bug report: it is the evidence that moves a family to Verified.

## Features

- **Chip operations:** Read, Read ID, Blank Check, Erase, Program, and Verify, with a chip ID check before any write.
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
