# BurnKit user guide

How each part of BurnKit works. For the support status of chips and how to report a problem, see the [README](../README.md).

## Testing SRAM

Open the chip picker and select the exact DIP part marked **SRAM test**. The hex view shows a field of `0xFF` the size of the chip, marked **Not read**; it is not data from the chip. An open image is kept and returns when you select another chip. **Test** in the toolbar opens the test dialog with the tests, a log of each result, and the T48 socket position. Press Space to run the tests, then again for the next chip. The picker includes AS6C4008-55PCN (512 KiB), AS6C62256-55PCN (32 KiB), AS6C6264-55PCN (8 KiB), and 15 generic and Winbond parts from the catalog (6116, 61256, 628128, W24256, and others), which have not been run on hardware.

**Data bus** and **Address bus** are selected by default and use a small number of SRAM writes and reads. For the AS6C4008-55PCN on T48 firmware 00.1.39, **Memory cells** runs the programmer's Unit test. With the other profiles or firmware versions, **Memory cells** uses the host-side patterns. Running any of these tests changes SRAM contents. These profiles have no automatic pin-contact check. Both quick tests and all seven host-side patterns passed on a physical T48 with an AS6C4008-55PCN. Physical validation of the two smaller parts is pending.

## Working with image files

Use **File → Open Image…** (⌘O) to open a raw BIN, an Intel HEX file (`.hex`, `.ihx`, `.ihex`), a Motorola S-Record file (`.srec`, `.s19`, `.s28`, `.s37`, `.mot`), or a JEDEC fuse map for a PLD. The hex view shows the address, bytes, ASCII, and CRC-32. Images can be up to 128 MiB; HEX and S-Record text files up to 512 MiB.

BurnKit detects the format from the content first. If the first line is a complete Intel HEX or S-Record record, the file is read in that format whatever its extension, so a mislabeled file still opens correctly. Otherwise the extension decides. A text file with any other extension that is not HEX or S-Record is rejected rather than loaded as binary; rename it to `.bin` to load its bytes as they are.

HEX and S-Record files are read strictly. A bad checksum, a malformed or unsupported record, records after the end record, a HEX data record that crosses a 64 KiB segment, an S-Record count that does not match, data that spans more than 128 MiB, and two records that give the same address different values are errors that name the line. Overlapping records with identical values are accepted. A missing end record is a warning: the file still opens, but only through the preview, because it may be truncated.

These files are addressed and may be sparse. BurnKit flattens them into the image buffer from a base address, which defaults to the lowest data address, so an EPROM image based at `0xF0000` starts at buffer offset 0. Gaps between data ranges and any bytes between the base and the data are filled with `0xFF`. A contiguous file that starts at address 0 opens immediately. Any other file first shows a preview with the format, address range, data ranges, gaps and their total size, fill value, and start address, where you can change the base address before the image replaces the current one. The buffer header then shows the format, address range, base address, and gaps.

**File → Save As…** (⌘S) exports the selected buffer as BIN, Intel HEX, or S-Record. BIN is written byte for byte. HEX and S-Record use 16-byte records starting at the image's base address and keep its start address. HEX adds extended linear address records (I32HEX) once the image reaches past 64 KiB; S-Record uses S1, S2, or S3 records by address width, followed by a count record and the matching S9, S8, or S7 end record.

When a chip is selected, a shorter image is padded with `0xFF` to the full code region for Program and Verify, while an image larger than the region is rejected before any hardware write. These rules are the same for every format.

## Reading a chip

![Pin contact check showing three pins without contact on the socket diagram](screenshots/contact-check.png)

On a T48, select the base **SST39SF040** entry for the DIP-32 chip installed directly in the ZIF socket. **Read** puts the code region in **Chip dump**. **Read ID**, **Blank Check**, and **Check Contacts** are in the operations menu. The inspector shows the socket orientation. Before a read or write, the T48 checks that every tested chip pin makes contact with the socket and stops the job if any does not. **Check Contacts** runs only that check and writes nothing to the chip. When pins have no contact, BurnKit opens the placement diagram with those pins hatched and numbered, and lists them with their ZIF positions; reseat the chip and close the lever. The inspector keeps the pins marked. When no tested pin makes contact, it reports an empty socket or an open lever instead. BurnKit also shows the diagram when the chip ID differs from the catalog. The pin contact check has been run on a physical T48.

**Stable Read…** in the operations menu reads the region two to five times in one programmer session, for chips that are old, marginal, or badly seated and may return different bytes without an error. It is offered wherever Read is. Each pass is compared with the first as it completes, and the activity panel shows which pass is being read. When every pass is identical, the result becomes the chip dump and the buffer header marks it as stable with the pass count, so it can be told apart from a single read. When any pass differs, the activity panel reports which passes differed from the first, how many bytes differ in how many runs, and the first differing addresses; the unreliable data is discarded and the previous chip dump is kept. Run a plain **Read** if you need that data anyway. An interrupted stable read also keeps the previous dump. Stable reads are covered by tests against a scripted programmer but have not yet run on a physical T48.

For the same chip, **Verify** compares the selected image or chip dump with the entire 512 KiB code region. **Program** erases the chip, checks that it is blank, writes the selected buffer, and verifies every byte. Each of these steps, the contact and ID checks, and skipping blank blocks can be switched off in the Program dialog; the choice is remembered. **Erase** in the operations menu erases the chip and checks that the region is blank. Program and Erase both require confirmation. These operations passed on a physical T48. The physical USB interruption test also passed, with no automatic retry after reconnection. See the [hardware validation record](t48-integration.md#program-erase-and-verify-desktop-validation).

## Microcontrollers

Microcontrollers in the ZIF socket can be read, erased, programmed, and verified on a T48. For a chip the catalog allows to be programmed in circuit, the inspector shows **ICSP wiring**: each pin of the programmer's ICSP header, its signal, and the chip pin or signal it goes to. Pin numbers are given for 8-pin EEPROMs and flash in 8-pin packages; for MCUs, connect by signal name.

To run jobs on the chip's board, set **Connection** to **ICSP** in the inspector; the in-circuit-only entries (`(ISP)`, `(ICSP)`) always use it. The programmer leaves the target unpowered unless **Power target from programmer** is on; it turns off again when you choose another chip. Over ICSP there is no contact check, so Program, Erase, and Write Config need a chip with an ID: BurnKit reads it before writing and stops when it does not match, and Program always checks it. Chips without an ID (most I²C and Microwire EEPROMs) can only be read, verified, and blank-checked over ICSP. Jobs over ICSP have not yet been confirmed on a physical T48.

For an MCU with an EEPROM, the buffer toolbar shows **Code** and **EEPROM**. The selected region applies to **Read**, **Stable Read…**, **Verify**, and **Program**, and to the next image you open: an `.eep` file is opened with **EEPROM** selected. A dump or image keeps its region, shown in the buffer header, and is only programmed or verified into that region. **Blank Check** covers the code memory only.

**Erase** clears the whole MCU: code, EEPROM, and lock bits; some parts also reset their configuration. Programming the code memory with the erase step does the same. Programming the EEPROM never erases the chip: the erase, blank check, and skip-blank steps are not offered, and each EEPROM byte is written over in place. One-time-programmable parts (PIC12C, PIC16C, 87C51) are programmed without the erase step.

For an MCU with configuration words, the toolbar switch also shows **Config**. It lists each word by the catalog's name (`lfuse`, `hfuse`, `efuse`, `lock` on AVR; `word1`… and `user_id0`… on PIC; `fuse` and `lock` on 8051), with its mask, factory value, the value on the chip, and a proposed value. On most AVR and PIC parts and on the AT89S8252 and AT89S8253 the bits are named under each word (`CKSEL`, `SPIEN`, `BODLEVEL` on AVR; `FOSC`, `MCLRE`, `CP` on PIC; `SERIALPRG`, `X2`, `CLKSEL` on 8051) with their proposed value; a single bit toggles on click. On AVR and 8051, a programmed bit is 0. AVR bit names come from the avr-libc device headers or avrdude, PIC field names from gputils, and 8051 fuse names from the Atmel datasheets; other parts show the words only.

- **Read** reads every word. Until then nothing can be proposed.
- Type a new hex value in **Proposed**, or **Defaults** for the factory values. Changed words are highlighted.
- **Write** lists each change, on chip beside proposed, with the bits it changes, and asks for a confirmation. Changes that can disable programming in the socket are marked with their risk and need a second confirmation: lock bits; on AVR parts with named bits, a change of RSTDISBL, SPIEN, DWEN, an unnamed bit (programming access), or CKSEL, CKOPT, PLLCK, INTCAP (clock source); on other AVR parts the whole `hfuse` and `lfuse`; on PIC parts with named fields, code, data, or write protection (lock bits), MCLRE, LVP, MODE, or an unnamed bit (programming access), and FOSC or OSC (clock source); other PIC words whole; and AT89/AT90 fuse bytes.
- The write is refused if the chip no longer holds the values shown; read it again. After the write, every word is read back. A word that reads back otherwise is marked; on PIC and 8051 parts some bits change only with a chip erase.

After an erase, the MCU keeps whatever configuration the erase left. None of this has been run on hardware.

## Comparing the image with a chip dump

![Comparison of an image with a chip dump, with differing bytes highlighted](screenshots/compare.png)

When both an image and a chip dump are loaded, **Compare** in the buffer toolbar compares them byte by byte; its tooltip says what is missing when it is unavailable. The summary shows whether they are identical or how many bytes differ in how many runs, with the first and last differing address. Differing bytes are highlighted in the hex view, and hovering one shows the other buffer's value. The comparison is discarded as soon as either buffer or the selected chip changes.

The size rule matches Verify. When a chip is selected and the image fits in its code or EEPROM region, the image is padded with `0xFF` to the region size before comparing, so Compare reports the differences Verify would find. Without a chip, for a PLD fuse map, or when the image is larger than the region, the buffers are compared as they are; the bytes past the end of the shorter buffer are not compared, and the summary says which buffer is shorter and by how much.

**Next difference** (⌘G) and **Previous difference** (⇧⌘G), or the arrow buttons next to the summary, select the start of the neighbouring run and scroll to it, wrapping around at the ends with a note. A difference past the end of the shorter buffer is shown in the other one. **Image** and **Chip dump** switch the view while keeping the same address at the top, so you can flip between them. Up to 65,536 runs are indexed for fast navigation; beyond that the totals stay exact and further runs are found by scanning.

Click a byte to select it and move the selection with the arrow keys, Page Up, Page Down, Home, and End. The **Byte inspector** below the chip inspector shows the selected address in hex and decimal, the byte as hex, decimal, binary, and ASCII, and the 16- and 32-bit little- and big-endian values that start there.

## Testing logic ICs

Find the part by its marking (`SN74LS148N`) or catalog number (`74148`), place it in the socket as the diagram shows, and choose **Logic Test** in the toolbar or press Space. The page lists every test vector by chip pin in the catalog's notation. BurnKit powers the chip on the pins the catalog lists and applies every test vector twice, once with pull-ups and once with pull-downs. The result is marked in the table: each vector passes or fails, and a pin that differed shows the expected and the observed level (`H→L`; `Z` is floating, `↕` is low with the pull-ups and high with the pull-downs). The inspector marks those pins on the socket diagram.

![Logic IC test with failing vectors and the failing pins marked on the socket](screenshots/logic-test.png)

**Auto-Find…** in the operations menu tries every catalog part with the chosen pin count and lists the ones that pass. Candidates put supply and ground on different pins, so an unknown chip may be powered in ways it was not designed for; the dialog lists the pin layouts and asks for confirmation. The scan can be stopped between candidates. Logic tests follow the protocol code and scripted tests; they have not yet been confirmed on a physical T48.

## Programmer self-test

**Autodetect…** with the SPI filter of the chip picker reads the JEDEC ID of a 25-series SPI flash, 8-pin in DIP-8 or on a SOIC-8 adapter, or 16-pin on a SOIC-16 adapter, and lists the catalog parts with that ID. The programmer powers the chip for the read, so the dialog asks for confirmation that it is SPI flash. An ID of all zeros or all ones means no chip answered. Autodetect follows the protocol code and scripted tests; it has not yet been run on a physical T48.

**Diagnostics** in the status bar shows the programmer model and firmware and runs the T48 self-test. The test switches each VPP, VCC, and ground driver on by itself, drives every I/O pin low and high, and checks that the overcurrent protection trips. The result is listed per test, and faulty socket contacts are marked on the diagram.

![Diagnostics dialog with the programmer self-test results](screenshots/self-test.png)

The ZIF socket must be empty and nothing may be connected to the ICSP port, because the test applies power and ground to every pin. BurnKit asks you to confirm that before each run. BurnKit does not update programmer firmware. The self-test has not yet been confirmed on a physical T48.

## Demo mode

The workspace can also be previewed without hardware by opening the development server with `?demo=1` (for example, `http://localhost:1420/?demo=1`). In the demo, choose **Ready**, select **SST39SF040**, and use **Open Image…** to load a matching sample image. The demo image selector also offers a based Intel HEX file with a gap, which opens the import preview. After a demo **Read**, **Compare** shows a dump that differs from the sample image in five runs, including the first and last bytes of the chip. The demo chip response can simulate a blank chip, ID mismatch, missing contact on three pins, an empty socket, verification mismatch, unstable read (for **Stable Read…**), or USB disconnect.
