# Contributing

Issues and pull requests are welcome.

- The launcher is written in Rust. Keep dependencies few: the binary should stay small and need nothing at run time.
- Before a pull request run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. On Linux and macOS the test suite includes a smoke test that drives the whole flow in a pseudo terminal with a fake chat history and a stub `claude`.
- If you change the intro, regenerate the README animation with `cargo run --release --example render_demo`.
- If you change something that affects speed or memory, run `cargo test --release --test budgets -- --ignored --nocapture`.
- Pull requests target `main` and need the CI checks to pass.

## Releasing

Releases ship only from release branches, never from `main`.

1. Set the version in `Cargo.toml` and write its section in `CHANGELOG.md` by hand. That one section becomes the GitHub release notes, ships inside the npm package and shows in the app's What's new page and update prompt.
2. Push a branch named `release/<version>`, for example `release/1.1.0`, with the same version as `Cargo.toml`.
3. The release workflow runs CI, builds every target, tags `v<version>` on that commit, publishes the GitHub release and then publishes to npm after approval in the `release` environment.
4. Merge the release branch back into `main`.

A version ships once. A fix after a release goes out as a new version on a new release branch, and pushing again to a released branch stops at the first check.
