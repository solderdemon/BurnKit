# BurnKit's fork of minipro-core

This directory is BurnKit's fork of [`minipro-core`](https://gitlab.com/arcturus8081/minipro-rs) 0.14.1 from crates.io, under the same GPL-3.0-or-later license. BurnKit owns it: protocol, catalog, and operation changes land here, in the same commit as the app code that needs them, and run in the same CI.

The crate keeps its upstream name, version, and formatting so that upstream changes still merge and fixes can be offered back. `rustfmt.toml` stops `cargo fmt` from reformatting it. Comments on BurnKit's changes are marked `BurnKit`.

## Rules

- Change the fork when the app needs something the library lacks; do not work around the library in the app.
- Keep changes close to upstream's structure, and mark them `BurnKit` in a comment.
- Record every change in the list below, as fix or addition.
- Offer fixes upstream where they are not BurnKit-specific.
- A protocol change for a programmer is tested against a scripted transport, and stays Experimental until it runs on that programmer. Command bytes for a model come from hardware captures or upstream code, never from guesswork.

## Changes from 0.14.1

### Fixes (candidates for upstream)

| Area | Change | File |
| --- | --- | --- |
| Catalog | `code_memory_bytes` no longer multiplies word-organised chips by the word size: the catalog already lists their size in bytes (AM27C1024: `0x20000`). | `src/device.rs` |
| Operations | SRAM tests write word-organised chips at word addresses, as `read_chip_buffer` reads them. | `src/operations.rs` |
| Operations | The SRAM address pattern writes each address byte in its own pass, so chips over 256 bytes have every address line checked. | `src/operations.rs` |
| TL866II+/T48 | GAL erase sends the erase mode of the device (`0x3d` for 22V10, `0x3f` for 16V8 and 20V8) instead of `1`. | `src/protocol/tl866iiplus.rs` |
| TL866II+/T48 | JEDEC rows carry their exact bit count, and a short row reply is an error instead of truncated data. | `src/protocol/tl866iiplus.rs`, `src/protocol/mod.rs` |

### Additions for BurnKit

| Area | Change | File |
| --- | --- | --- |
| USB | `UsbTransport` seam, so a session can run on a scripted transport; `UsbObserver` sees every transfer, for job traces; PID constants and `model_for_pid`. | `src/usb.rs` |
| Handle | `open_with_transport`, `open_with_device`, and `open_observed`. | `src/handle.rs` |
| Tests | `ScriptedTransport` behind the `scripted-usb` feature, for downstream tests. | `src/scripted_usb.rs`, `Cargo.toml` |
| Catalog | `list_device_records_for_model` and `list_logic_device_records` build every device record in one pass; list items carry chip type and protocol. | `src/database.rs` |
| Self-test | `hardware_check_report` returns the T48 self-test per group and pin driver, and resets the drivers after a failed transfer. | `src/protocol/self_test.rs`, `src/protocol/t48.rs`, `src/operations.rs` |

## Comparing with upstream

```bash
mkdir -p /tmp/minipro-core-upstream
curl -sL https://crates.io/api/v1/crates/minipro-core/0.14.1/download | tar xz -C /tmp/minipro-core-upstream
diff -ru /tmp/minipro-core-upstream/minipro-core-0.14.1 src-tauri/vendor/minipro-core -x target -x Cargo.lock -x .cargo-ok -x BURNKIT.md
```

To take a newer upstream release, diff it against 0.14.1, apply that diff here, and update the version in this file.
