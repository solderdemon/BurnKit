# BurnKit

Desktop application for chip programmers, built with Tauri, React and Rust.

BurnKit uses [minipro-core](https://github.com/Arcturus808/minipro-rs) for programmer access. The diagnostics screen can run a destructive five-pattern SRAM test using the Standard SRAM 628512 profile on a T48. Confirm the chip and placement before starting: this profile does not provide an automatic pin-contact check.

## Working with BIN files

Use **File → Open BIN…** (⌘O) to inspect a raw image up to 128 MiB. The hex view shows the address, bytes, ASCII, and CRC-32. **File → Save BIN As…** (⌘S) exports the selected buffer byte for byte. When a chip is selected, a shorter image is padded with `0xFF` to the full code region for Program and Verify, while an image larger than the region is rejected.

## Reading a chip

On a T48, select the base **SST39SF040** entry for the DIP-32 chip installed directly in the ZIF socket. **Read** puts the code region in **Chip dump**. **Read ID** and **Blank Check** are in the operations menu. Use **Socket placement…** in the inspector to review the orientation. BurnKit also shows the diagram when the T48 reports missing contacts or the chip ID differs from the catalog.

For the same chip, **Verify** compares the selected image or chip dump with the entire 512 KiB code region. **Program** erases the chip, checks that it is blank, writes the selected buffer, and verifies every byte. **Erase** in the operations menu erases the chip and checks that the region is blank. Program and Erase both require confirmation. These operations passed on a physical T48. A physical USB interruption during programming remains to be tested.

## Development

Install Rust, Bun and the platform prerequisites for Tauri 2, then run:

```sh
bun install
bun run tauri dev
```

The programmer check requires a supported USB programmer and appropriate system permissions.

The workspace can also be previewed without hardware by opening the development server with `?demo=1` (for example, `http://localhost:1420/?demo=1`). In the demo, choose **Ready**, select **SST39SF040**, and use **Open BIN…** to load a matching sample image. The demo chip response can simulate a blank chip, ID mismatch, missing contact, verification mismatch, or USB disconnect.
