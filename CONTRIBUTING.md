# Contributing

Issues and pull requests are welcome.

- The launcher is written in Rust. Keep dependencies few. The binary should stay small and need nothing at run time.
- The code has no comments. Clear names, small functions and early returns do that job, and files stay around 500 lines.
- Before a pull request run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. On Linux and macOS the test suite includes a smoke test that drives the whole flow in a pseudo terminal with a fake chat history and a stub `claude`. If you touch `npm/` or `stores/`, also run `node --test npm/test/*.test.mjs stores/*.test.mjs`.
- If you change Home, a skin or an intro, make its pictures again. The commands are in Building from source in [GUIDE.md](GUIDE.md#building-from-source).
- If you change what the launcher does, reads, writes or sends, change [GUIDE.md](GUIDE.md), [SECURITY.md](SECURITY.md) and [PRIVACY.md](PRIVACY.md) in the same pull request.
- `cargo run` ends with `exit code: 10` when you leave with Ctrl+Q. That is expected, see Building from source in [GUIDE.md](GUIDE.md#building-from-source).
- A build from `cargo run` keeps the tab status hooks of your installed launcher. To test hook changes with your own build, pipe a hook event as JSON into `claude-launcher hook`.
- If you change something that affects speed or memory, run `cargo test --release --test budgets -- --ignored --nocapture`.
- Pull requests target `main`. Run the checks above locally before opening one, since CI runs only on pull requests into release branches and inside every release.

## Releasing

Releases ship only from release branches, never from `main`.

1. Set the version in `Cargo.toml` and write its section in `CHANGELOG.md` by hand. That one section becomes the GitHub release notes, ships inside the npm package and shows in the app's What's new page and update prompt.
2. Push a branch named `release/<version>`, for example `release/1.1.0`, with the same version as `Cargo.toml`, cut from `main`.
3. A repository admin tags the head of that branch with `git tag v<version> origin/release/<version>` and `git push origin v<version>`. Only admins can create `v*` tags.
4. The tag starts the release workflow. It checks that the tag sits on the head of `release/<version>` and matches `Cargo.toml` and `CHANGELOG.md`, runs CI, which also opens the new build with `npx` like a new user on clean Windows, macOS and Linux (`tests/first_start.py`), builds every target, publishes the GitHub release and then, after approval in the `release` environment, publishes to npm, crates.io and Chocolatey, updates the [Homebrew tap and Scoop bucket](https://github.com/BaranDev/homebrew-tap) and opens the winget pull request. Chocolatey uses the `CHOCO_API_KEY` secret of that environment, the last two use `STORES_TOKEN`.
5. The update of the tap starts [its own workflow](https://github.com/BaranDev/homebrew-tap/actions), which installs the new version from every store on clean computers and opens it like a new user. Read that run after every release.
6. Release branches stay after the release. All work reaches `main` first, through squash-merged feature branches.

A version ships once, since `v*` tags can't be moved or deleted. A fix after a release goes out as a new version on a new release branch.
