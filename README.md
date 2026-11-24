# BurnKit

Desktop application for chip programmers, built with Tauri, React and Rust.

BurnKit uses [minipro-core](https://github.com/Arcturus808/minipro-rs) for programmer access. The initial integration checks whether a supported programmer can be opened; chip operations are not implemented yet.

## Development

Install Rust, Bun and the platform prerequisites for Tauri 2, then run:

```sh
bun install
bun run tauri dev
```

The programmer check requires a supported USB programmer and appropriate system permissions.

`minipro-core` is licensed under GPL-3.0-or-later; consider its license requirements when distributing BurnKit.
