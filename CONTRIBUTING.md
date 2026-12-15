# Contributing to BurnKit

Changes come in as pull requests from forks. Once a pull request is merged into `main`, the change is accepted and goes out with the next release.

For a large feature or a change to how chips are written, [open an issue](https://github.com/solderdemon/BurnKit/issues) first, so the approach is agreed before you build it. The [roadmap](ROADMAP.md) lists what is planned. Small fixes can go straight to a pull request. To report a bug or a chip that works, see [Reporting a problem](README.md#reporting-a-problem).

## Workflow

1. Fork the repository and clone your fork.
2. Create a branch from `main`:

    ```sh
    git switch -c my-change
    ```

3. Make the change. [Development](README.md#development) covers the setup and the demo mode, which needs no hardware.
4. Run the checks:

    ```sh
    bun run build
    bun run check
    bun run test:rust
    ```

    The first build creates `dist`, which the Rust code needs to compile. `bun run format` fixes formatting.
5. Push the branch to your fork and open a pull request against `main`.
6. The same checks run on the pull request, and a maintainer reviews it. Push fixes to the same branch.
7. When the checks pass and the review is done, the maintainer merges it.

## Pull requests

- Keep each pull request to one change.
- Say what changes and why, and link the issue if there is one.
- Add screenshots for interface changes.
- Say how you tested it. For programmer operations, give the programmer model and firmware, the chip marking and package, and the result, or state that it was not tested on hardware.

## Code

- Follow the [project rules](AGENTS.md): English, four-space indentation, code grouped by feature.
- Add or update Rust tests when you change Rust behavior.
- Add interface text in both English and Ukrainian, in `src/shared/i18n`. If you do not know Ukrainian, say so in the pull request.
- Run `bun run notices` after changing dependencies, and commit the result.
- List changes to the vendored `minipro-core` in [its notes](src-tauri/vendor/minipro-core/BURNKIT.md).

## License

Contributions are licensed under [GPL-3.0-or-later](LICENSE), like the rest of BurnKit.
