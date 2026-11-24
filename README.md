# BurnKit

Desktop application for chip programmers, built with Tauri, React and Rust.

BurnKit uses [minipro-core](https://github.com/Arcturus808/minipro-rs) for programmer access. The diagnostics screen can run a destructive five-pattern SRAM test using the Standard SRAM 628512 profile on a T48. Confirm the chip and placement before starting: this profile does not provide an automatic pin-contact check.

## Working with BIN files

Use **File → Open BIN…** (⌘O) to inspect a raw image up to 128 MiB. The hex view shows the address, bytes, ASCII, and CRC-32. **File → Save BIN As…** (⌘S) exports the selected buffer byte for byte. Selecting a chip shows whether the buffer matches the code memory size.

## Reading a chip

On a T48, select the base **SST39SF040** entry for the DIP-32 chip installed directly in the ZIF socket. **Read** puts the code region in **Chip dump**. **Read ID** and **Blank Check** are in the operations menu. Use **Socket placement…** in the inspector to review the orientation. BurnKit also shows the diagram when the T48 reports missing contacts or the chip ID differs from the catalog.

## Development

Install Rust, Bun and the platform prerequisites for Tauri 2, then run:

```sh
bun install
bun run tauri dev
```

The programmer check requires a supported USB programmer and appropriate system permissions.

The workspace can also be previewed without hardware by opening the development server with `?demo=1` (for example, `http://localhost:1420/?demo=1`). In the demo, choose **Ready** and select **SST39SF040** to exercise the read-only controls. The demo chip response can simulate a blank chip, ID mismatch, missing contact, or USB disconnect. Verify, Program, and Erase remain unavailable.

`minipro-core` is licensed under GPL-3.0-or-later. BurnKit vendors version 0.14.1 with a USB timer fix; review its license and the provenance of bundled data before distribution.

## Code quality

Install the Rust `rustfmt` and `clippy` components with `rustup component add rustfmt clippy`. Use `bun run format` to format the code, or `bun run check` to check formatting, lint the frontend and Rust code, and build the frontend. Individual checks are available via `bun run format:check` and `bun run lint`.
