# Repository Guidelines

## Project Structure

- `src/` contains the Anton CLI, service, worker, filesystem watcher, and native desktop code. The Slint layout lives in `ui/appwindow.slint`.
- `engine/` is the scanning and definition-pack crate. Keep binary test fixtures in `engine/tests/fixtures/`. Rust integration tests live in `tests/`, and fuzz targets live in `fuzz/`.
- `web/` contains the legacy dashboard. See `web/src/components/` for views, `web/src/services/` for API and polling code, and `web/test/` for tests.
- `scripts/` holds qualification and maintenance tools. `macos/` and `containers/` hold platform packaging and container builds.

## Build and Development

- Use the Rust toolchain pinned in `rust-toolchain.toml`. Build the headless binaries with `cargo build --locked --no-default-features --bin anton --bin anton_api --bin anton_worker`.
- Run `cargo run --locked --bin anton_desktop` to open the native UI.
- From `web/`, run `npm ci` to install locked dependencies, `npm run dev` to start the dashboard, and `npm run build` to check the production bundle.

## Style and Naming

Use four-space Rust indentation, `snake_case` for functions and modules, and `PascalCase` for types. Run `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings`. Match the web code's two-space indentation and use `PascalCase.jsx` filenames for components.

## Testing

Run the CI backend suite with `cargo test --locked --workspace --no-default-features --features sandboxed-archives`. Use descriptive Rust `#[test]` names and isolated temporary directories for filesystem regressions. Run `./scripts/watcher-gate.sh` on native macOS for watcher changes, since development sandboxes can suppress FSEvents.

Run `npm test` from `web/` for Node tests in `test/*.test.js`. For UI changes, see the README's Playwright smoke test instructions.

## Commits and Pull Requests

Use short, descriptive commit subjects that name the change, such as “Add regression test coverage,” consistent with Git history. In pull requests, describe the behavior change, list the checks you ran and the platforms you tested, link related issues when available, and include screenshots for visible UI changes. Keep generated output, runtime data, and local credentials out of commits.
