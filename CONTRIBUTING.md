# Contributing

Issues and pull requests are welcome.

- The launcher is written in Rust. Keep dependencies few: the binary should stay small and need nothing at run time.
- Before a pull request run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. On Linux and macOS the test suite includes a smoke test that drives the whole flow in a pseudo terminal with a fake chat history and a stub `claude`.
- If you change the intro, regenerate the README animation with `cargo run --release --example render_demo`.
- If you change something that affects speed or memory, run `cargo test --release --test budgets -- --ignored --nocapture`.
- Pull requests target `main` and need the CI checks to pass.
