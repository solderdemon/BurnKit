# macOS release qualification

## Apple Silicon build

Build the local `aarch64-apple-darwin` app and disk image with the locked dependencies.

```sh
bun install --frozen-lockfile
bun run check
cargo test --manifest-path src-tauri/Cargo.toml --locked
bun run tauri build --target aarch64-apple-darwin --bundles app,dmg
```

On 2026-11-25, `bun run check` and all 13 Rust tests passed on Apple Silicon macOS 27.2.1 (26B131) at `18de1b3`. The tests cover oversized images and exclusive hardware reservations in Rust.

The local `burnkit_0.1.0_aarch64.dmg` passed `hdiutil verify`. Its SHA-256 was `f47da1395217d231dee064ac0bd5441e36c39bae65dd595f42f2ced820ab67c7`. The first disk-image attempt failed at `hdiutil create` in the execution sandbox. Bundling the compiled app outside the sandbox with `bun run tauri bundle --target aarch64-apple-darwin --bundles dmg --no-sign` succeeded.

The DMG mounted read-only and the app copied from it to an isolated test folder launched as `com.solderdemon.burnkit` 0.1.0, with a native `arm64` executable. The packaged app resolved the SST39SF040 profile and exported a 16-byte BIN matching the input byte for byte. **Check connection** first reported no programmer with USB detached and then reported **Connected · T48 · firmware 00.1.39** after the T48 was attached. The packaged app disabled Program and Verify for a 524,289-byte BIN against the 524,288-byte SST39SF040 profile while the T48 was connected.

## Hardware matrix

| Device or case | Evidence | Packaged qualification |
| --- | --- | --- |
| SST39SF040, DIP-32, direct ZIF | The T48 on firmware `00.1.39` passed full read, export, blank check, erase, program, and verify from the debug build. This part is parallel flash. | Read, export, Read ID, Verify, and Blank Check passed. Packaged erase and program remain open. |
| SPI NOR | An exact part and adapter have yet to be recorded. | Run the applicable cycle and compare against a known reference image. |
| EEPROM | An exact part and adapter have yet to be recorded. | Run the applicable cycle and compare against a known reference image. |
| Rejected jobs | Rust tests cover oversized images and exclusive hardware reservations. | The packaged app blocked an oversized image and disabled operation controls during an active job. On 2026-12-10 the operator reported that a physical ID mismatch stopped Erase and Program and that a second job during an active one was refused; see the [record](t48-integration.md#safety-checks-in-the-packaged-app). |
| USB loss | The operator confirmed the physical programming interruption test for the debug build. | The packaged app preserved its previous dump during a physical read interruption and read successfully after reconnection. |

The [T48 integration record](t48-integration.md) has the earlier hardware results. The current app enables the normal chip operations only for the qualified SST39SF040 profile. SPI NOR and EEPROM each need an exact profile and real-hardware validation before the operation controls can be enabled for release.

On 2026-11-25 the operator confirmed the SST39SF040 installed directly in the T48 ZIF socket. The packaged app read and exported 524,288 bytes, matched the expected chip ID `0xBFB7`, verified the full region against its dump, and detected the first non-blank byte at `0x00000000`.

The operator unplugged the T48 during a subsequent Read. The packaged app reported that the transaction could not end, required reconnection, and kept the previous complete dump available for export. After USB reconnection and an explicit connection check, a manually started Read again completed. The baseline export, retained export, and fresh readback matched byte for byte. All three had CRC-32 `54783345` and SHA-256 `bb4b832d3a7b25c6172781ef01d47711f2738be0932fc1843d46d2698b09d87f`.

## Signing and notarization

The development Mac reported zero valid code-signing identities on 2026-11-25. The local test build has only a linker-generated ad hoc signature on the executable. Strict bundle signature verification failed because the bundle has no resource seal.

The [release workflow](../.github/workflows/release.yml) signs, notarizes, and staples the app and the DMG when the six Apple secrets listed in the [README](../README.md#releases) are set, and checks both with `codesign`, `spctl`, and `stapler`; no signed run has happened yet. For distribution outside the Mac App Store, configure a Developer ID Application identity and notarization credentials for Tauri. Build with the Hardened Runtime and a secure signing timestamp, then notarize and staple the distribution disk image. Verify the app signature and test a fresh download on Apple Silicon with Gatekeeper enabled. [Tauri signing configuration](https://v2.tauri.app/distribute/sign/macos/) · [Apple notarization requirements](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) · [Apple packaging and verification](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution)

## Draft dependency notices

| Component in the build | License or provenance recorded in the repository |
| --- | --- |
| Vendored `minipro-core` 0.14.1 | GPL-3.0-or-later. BurnKit includes local changes: USB timeouts, a scripted transport for tests, and a one-pass listing of device records. The full license is in the [vendored source](../src-tauri/vendor/minipro-core/LICENSE). |
| `infoic.xml.gz` | The XML header states GPL-3.0-or-later and identifies XGPro 12.90 as the source of the T48 catalog entries. Confirm redistribution terms for the catalog data. |
| `logicic.xml.gz` | Vendored with `minipro-core`. The embedded XML has no license header. Confirm its source and redistribution terms. |
| React, React DOM, Phosphor Icons | MIT per the installed package metadata. |
| Tauri JavaScript API and opener plugin | MIT or Apache-2.0 per the installed package metadata. |

BurnKit is distributed under GPL-3.0-or-later ([LICENSE](../LICENSE)). `bun run notices` generates [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) from `cargo metadata` (every normal dependency of the app crate, on every platform) and the production npm dependencies, and `bun run check` fails when it is out of date. The bundle ships both files. Before public distribution, confirm the embedded data terms and have the notices reviewed. The currently qualified operations use embedded catalogs with no external algorithm path configured.
