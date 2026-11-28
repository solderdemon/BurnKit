# BurnKit

Desktop application for chip programmers, built with Tauri, React and Rust.

BurnKit uses [minipro-core](https://github.com/Arcturus808/minipro-rs) for programmer access.

## Testing SRAM

Open the chip picker and select the exact DIP part marked **SRAM test**. BurnKit replaces the buffer view with the test workspace and shows the T48 socket position, the selected tests, and each result. The picker includes AS6C4008-55PCN (512 KiB), AS6C62256-55PCN (32 KiB), and AS6C6264-55PCN (8 KiB).

**Data bus** and **Address bus** are selected by default and use a small number of SRAM writes and reads. For the AS6C4008-55PCN on T48 firmware 00.1.39, **Memory cells** runs the programmer's Unit test. **Pattern scan** runs the seven host-side data and address patterns. With the other profiles or firmware versions, **Memory cells** uses the host-side patterns. Running any of these tests changes SRAM contents. These profiles have no automatic pin-contact check. Both quick tests and all seven host-side patterns passed on a physical T48 with an AS6C4008-55PCN. Physical validation of the two smaller parts is pending.

## Working with BIN files

Use **File → Open BIN…** (⌘O) to inspect a raw image up to 128 MiB. The hex view shows the address, bytes, ASCII, and CRC-32. **File → Save BIN As…** (⌘S) exports the selected buffer byte for byte. When a chip is selected, a shorter image is padded with `0xFF` to the full code region for Program and Verify, while an image larger than the region is rejected.

## Reading a chip

On a T48, select the base **SST39SF040** entry for the DIP-32 chip installed directly in the ZIF socket. **Read** puts the code region in **Chip dump**. **Read ID** and **Blank Check** are in the operations menu. Use **Socket placement…** in the inspector to review the orientation. BurnKit also shows the diagram when the T48 reports missing contacts or the chip ID differs from the catalog.

For the same chip, **Verify** compares the selected image or chip dump with the entire 512 KiB code region. **Program** erases the chip, checks that it is blank, writes the selected buffer, and verifies every byte. **Erase** in the operations menu erases the chip and checks that the region is blank. Program and Erase both require confirmation. These operations passed on a physical T48. The physical USB interruption test also passed, with no automatic retry after reconnection. See the [hardware validation record](docs/t48-integration.md#program-erase-and-verify-desktop-validation).

## Development

Install Rust, Bun and the platform prerequisites for Tauri 2, then run:

```sh
bun install
bun run start
```

The programmer check requires a supported USB programmer and appropriate system permissions.

The workspace can also be previewed without hardware by opening the development server with `?demo=1` (for example, `http://localhost:1420/?demo=1`). In the demo, choose **Ready**, select **SST39SF040**, and use **Open BIN…** to load a matching sample image. The demo chip response can simulate a blank chip, ID mismatch, missing contact, verification mismatch, or USB disconnect.
