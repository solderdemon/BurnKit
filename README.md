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

The screenshots in this file come from the hardware-free demo mode described under [Development](#development).

## Testing SRAM

Open the chip picker and select the exact DIP part marked **SRAM test**. BurnKit replaces the buffer view with the test workspace and shows the T48 socket position, the selected tests, and each result. The picker includes AS6C4008-55PCN (512 KiB), AS6C62256-55PCN (32 KiB), and AS6C6264-55PCN (8 KiB).

**Data bus** and **Address bus** are selected by default and use a small number of SRAM writes and reads. For the AS6C4008-55PCN on T48 firmware 00.1.39, **Memory cells** runs the programmer's Unit test. **Pattern scan** runs the seven host-side data and address patterns. With the other profiles or firmware versions, **Memory cells** uses the host-side patterns. Running any of these tests changes SRAM contents. These profiles have no automatic pin-contact check. Both quick tests and all seven host-side patterns passed on a physical T48 with an AS6C4008-55PCN. Physical validation of the two smaller parts is pending.

## Working with image files

Use **File → Open Image…** (⌘O) to open a raw BIN, an Intel HEX file (`.hex`, `.ihx`, `.ihex`), a Motorola S-Record file (`.srec`, `.s19`, `.s28`, `.s37`, `.mot`), or a JEDEC fuse map for a PLD. The hex view shows the address, bytes, ASCII, and CRC-32. Images can be up to 128 MiB; HEX and S-Record text files up to 512 MiB.

BurnKit detects the format from the content first. If the first line is a complete Intel HEX or S-Record record, the file is read in that format whatever its extension, so a mislabeled file still opens correctly. Otherwise the extension decides. A text file with any other extension that is not HEX or S-Record is rejected rather than loaded as binary; rename it to `.bin` to load its bytes as they are.

HEX and S-Record files are read strictly. A bad checksum, a malformed or unsupported record, records after the end record, a HEX data record that crosses a 64 KiB segment, an S-Record count that does not match, data that spans more than 128 MiB, and two records that give the same address different values are errors that name the line. Overlapping records with identical values are accepted. A missing end record is a warning: the file still opens, but only through the preview, because it may be truncated.

These files are addressed and may be sparse. BurnKit flattens them into the image buffer from a base address, which defaults to the lowest data address, so an EPROM image based at `0xF0000` starts at buffer offset 0. Gaps between data ranges and any bytes between the base and the data are filled with `0xFF`. A contiguous file that starts at address 0 opens immediately. Any other file first shows a preview with the format, address range, data ranges, gaps and their total size, fill value, and start address, where you can change the base address before the image replaces the current one. The buffer header then shows the format, address range, base address, and gaps.

**File → Save As…** (⌘S) exports the selected buffer as BIN, Intel HEX, or S-Record. BIN is written byte for byte. HEX and S-Record use 16-byte records starting at the image's base address and keep its start address. HEX adds extended linear address records (I32HEX) once the image reaches past 64 KiB; S-Record uses S1, S2, or S3 records by address width, followed by a count record and the matching S9, S8, or S7 end record.

When a chip is selected, a shorter image is padded with `0xFF` to the full code region for Program and Verify, while an image larger than the region is rejected before any hardware write. These rules are the same for every format.

## Reading a chip

![Pin contact check showing three pins without contact on the socket diagram](docs/screenshots/contact-check.png)

On a T48, select the base **SST39SF040** entry for the DIP-32 chip installed directly in the ZIF socket. **Read** puts the code region in **Chip dump**. **Read ID**, **Blank Check**, and **Check Contacts** are in the operations menu. Use **Socket placement…** in the inspector to review the orientation. Before a read or write, the T48 checks that every tested chip pin makes contact with the socket and stops the job if any does not. **Check Contacts** runs only that check and writes nothing to the chip. When pins have no contact, BurnKit opens the placement diagram with those pins hatched and numbered, lists them with their ZIF positions, and asks you to reseat the chip and close the lever. When no tested pin makes contact, it reports an empty socket or an open lever instead. BurnKit also shows the diagram when the chip ID differs from the catalog. The pin contact check follows the protocol code and scripted tests; it has not yet been confirmed on a physical T48.

**Stable Read…** in the operations menu reads the region two to five times in one programmer session, for chips that are old, marginal, or badly seated and may return different bytes without an error. It is offered wherever Read is. Each pass is compared with the first as it completes, and the activity panel shows which pass is being read. When every pass is identical, the result becomes the chip dump and the buffer header marks it as stable with the pass count, so it can be told apart from a single read. When any pass differs, the activity panel reports which passes differed from the first, how many bytes differ in how many runs, and the first differing addresses; the unreliable data is discarded and the previous chip dump is kept. Run a plain **Read** if you need that data anyway. An interrupted stable read also keeps the previous dump. Stable reads are covered by tests against a scripted programmer but have not yet run on a physical T48.

For the same chip, **Verify** compares the selected image or chip dump with the entire 512 KiB code region. **Program** erases the chip, checks that it is blank, writes the selected buffer, and verifies every byte. **Erase** in the operations menu erases the chip and checks that the region is blank. Program and Erase both require confirmation. These operations passed on a physical T48. The physical USB interruption test also passed, with no automatic retry after reconnection. See the [hardware validation record](docs/t48-integration.md#program-erase-and-verify-desktop-validation).

## Comparing the image with a chip dump

![Comparison of an image with a chip dump, with differing bytes highlighted](docs/screenshots/compare.png)

When both an image and a chip dump are loaded, **Compare** in the buffer toolbar compares them byte by byte; its tooltip says what is missing when it is unavailable. The summary shows whether they are identical or how many bytes differ in how many runs, with the first and last differing address. Differing bytes are highlighted in the hex view, and hovering one shows the other buffer's value. The comparison is discarded as soon as either buffer or the selected chip changes.

The size rule matches Verify. When a chip is selected and the image fits in its code region, the image is padded with `0xFF` to the region size before comparing, so Compare reports the differences Verify would find. Without a chip, for a PLD fuse map, or when the image is larger than the region, the buffers are compared as they are; the bytes past the end of the shorter buffer are not compared, and the summary says which buffer is shorter and by how much.

**Next difference** (⌘G) and **Previous difference** (⇧⌘G), or the arrow buttons next to the summary, select the start of the neighbouring run and scroll to it, wrapping around at the ends with a note. A difference past the end of the shorter buffer is shown in the other one. **Image** and **Chip dump** switch the view while keeping the same address at the top, so you can flip between them. Up to 65,536 runs are indexed for fast navigation; beyond that the totals stay exact and further runs are found by scanning.

Click a byte to select it and move the selection with the arrow keys, Page Up, Page Down, Home, and End. The **Byte inspector** below the chip inspector shows the selected address in hex and decimal, the byte as hex, decimal, binary, and ASCII, and the 16- and 32-bit little- and big-endian values that start there.

## Testing logic ICs

Select a part under the **Logic** filter in the chip picker, place it in the socket as the diagram shows, and choose **Run Logic Test**. BurnKit powers the chip on the pins the catalog lists and applies every test vector twice, once with pull-ups and once with pull-downs. The result lists each failing vector with the pins that differed, the expected level, and the observed one, and marks those pins on the socket diagram.

![Logic IC test with failing vectors and the failing pins marked on the socket](docs/screenshots/logic-test.png)

**Identify an unmarked logic IC…** tries every catalog part with the chosen pin count and lists the ones that pass. Candidates put supply and ground on different pins, so an unknown chip may be powered in ways it was not designed for; the dialog shows the pin layouts involved and asks for confirmation first. The scan can be stopped between candidates. Logic tests follow the protocol code and scripted tests; they have not yet been confirmed on a physical T48.

## Programmer self-test

**Diagnostics** in the status bar shows the programmer model and firmware and runs the T48 self-test. The test switches each VPP, VCC, and ground driver on by itself, drives every I/O pin low and high, and checks that the overcurrent protection trips. The result is listed per test, and faulty socket contacts are marked on the diagram.

![Diagnostics dialog with the programmer self-test results](docs/screenshots/self-test.png)

The ZIF socket must be empty and nothing may be connected to the ICSP port, because the test applies power and ground to every pin. BurnKit asks you to confirm that before each run. BurnKit does not update programmer firmware. The self-test has not yet been confirmed on a physical T48.

## Development

Install Rust, Bun and the platform prerequisites for Tauri 2, then run:

```sh
bun install
bun run start
```

The programmer check requires a supported USB programmer and appropriate system permissions.

The workspace can also be previewed without hardware by opening the development server with `?demo=1` (for example, `http://localhost:1420/?demo=1`). In the demo, choose **Ready**, select **SST39SF040**, and use **Open Image…** to load a matching sample image. The demo image selector also offers a based Intel HEX file with a gap, which opens the import preview. After a demo **Read**, **Compare** shows a dump that differs from the sample image in five runs, including the first and last bytes of the chip. The demo chip response can simulate a blank chip, ID mismatch, missing contact on three pins, an empty socket, verification mismatch, unstable read (for **Stable Read…**), or USB disconnect.
