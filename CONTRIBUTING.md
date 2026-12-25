# Contributing to DevHarbor

Thanks for helping make archiving fast and free for everyone. DevHarbor is
small on purpose — a pure Rust core, a thin Tauri shell, and a React UI —
so a first contribution can land in an afternoon.

## Project layout

```
crates/devharbor-core   Pure Rust engine: compress / list / extract / test / SHA-256.
                      No UI, fully unit-tested. Start here.
crates/devharbor-cli    The `devharbor` command-line tool (clap), same engine.
src-tauri/            Tauri 2 desktop shell — commands that wrap the core.
src/                  React + TypeScript UI.
```

## Setup

Requirements: Rust (stable), Node 20+.

```bash
git clone https://github.com/engsiam/devharbor.git
cd devharbor

# Core + CLI (works on any OS)
cargo test --workspace
cargo run -p devharbor-cli -- bench ./some-folder

# Desktop app
npm install
npm run tauri dev
```

On Linux, Tauri needs WebKitGTK development libraries
(`libwebkit2gtk-4.1-dev` on Debian/Ubuntu). Windows and macOS work out of
the box.

## Your first PR

1. Pick an issue labelled
   [`good first issue`](https://github.com/engsiam/devharbor/labels/good%20first%20issue)
   or [`help wanted`](https://github.com/engsiam/devharbor/labels/help%20wanted).
2. Comment on the issue so we don't duplicate work.
3. Branch from `main`, make the change, add a test in
   `crates/devharbor-core/tests/` if you touched the engine.
4. Run the checks below, then open the PR.

## Checks (CI runs the same)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
npm run build
```

## Ground rules

- **Safety first.** Extraction must never write outside the destination
  folder, never create symlinks from an archive, and never overwrite
  without an explicit flag. PRs that weaken these guarantees need a very
  good reason and tests.
- **Honest claims.** No benchmark numbers in docs/UI without the dataset
  and machine described. No "X× faster than …" marketing.
- **No RAR creation.** RAR compression is proprietary; we will never
  implement or claim it. (RAR *extraction* research is welcome — see the
  roadmap issues.)
- Keep the core dependency-light and UI-free.
- Match the existing style: `cargo fmt`, small functions, comments that
  explain *why*.

## Reporting bugs

Use the bug report template. Include your DevHarbor version, Windows
version, the archive format, and — if you can — a small file that
reproduces the problem. Never attach private files; a generated sample
is perfect.

## License

By contributing you agree your work is licensed under the MIT License.
