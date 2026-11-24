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

## Code quality

Install the Rust `rustfmt` and `clippy` components with `rustup component add rustfmt clippy`. Use `bun run format` to format the code, or `bun run check` to check formatting, lint the frontend and Rust code, and build the frontend. Individual checks are available via `bun run format:check` and `bun run lint`.
