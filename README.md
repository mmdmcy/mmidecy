# mmidecy

mmidecy is a native desktop IDE for small projects, written in Rust with egui. It opens a project folder, edits text files, runs the active file, and previews data and package files. It is not built on Electron, Tauri or a web view.


## Layout

- `Cargo.toml`, `Cargo.lock`: The Rust workspace and its locked dependencies.
- `crates/mmidecy-core/`: Runner detection, JSON tools, CSV preview, notebook overview, the package safety policy and the workspace model. It has no UI.
- `crates/mmidecy-desktop/`: The desktop shell (eframe/egui). It builds the `mmidecy` binary.
- `docs/architecture.md`: The workspace and its crates.
- `docs/product-vision.md`: The product goals.


## Status

| Check                                                | Linux | macOS | Windows |
|------------------------------------------------------|-------|-------|---------|
| `cargo fmt --all -- --check`                         | Y     | N     | N       |
| `cargo test -p mmidecy-core` (9 tests pass)          | Y     | N     | N       |
| `cargo clippy --workspace --all-targets -- -D warnings` | N  | N     | N       |
| `cargo run -p mmidecy-desktop` (the app starts)      | N     | N     | N       |

N: not run there. Clippy and the desktop build were not run: they compile eframe and its dependencies, which takes longer than the checks above.


## Run

```sh
cargo run -p mmidecy-desktop
```

It needs Rust 1.85 or newer (edition 2024).


## Current features

- A dark native UI, a folder picker and a project file list.
- A text editor with save.
- Run recipes for installed local tools: Python, Rust, JavaScript, TypeScript, Go, C, C++, Java, C#, PHP, Ruby, Lua, shell, PowerShell, R, Julia, Make and Jupyter notebooks.
- A command terminal panel.
- JSON validation and formatting.
- CSV preview, with delimiter detection and colours by type.
- An overview of `.ipynb` notebooks.
- A package safety overview for Cargo, npm, Python requirements and Go modules.
- A default upgrade policy: no automatic upgrades, and a 14-day minimum age for a release.


## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```


## Privacy

Do not commit private notes, local runtime state, credentials, tokens, databases, logs or machine-specific setup. Local agent instructions are ignored through `.gitignore`.


## TODO

- A full file tree with folders and search.
- Long-running commands that do not block the UI.
- A PTY-backed terminal.
- Syntax highlighting and language-aware editing.
- Notebook cell editing and execution through local Jupyter kernels.
- Lockfile and hash-policy checks for dependencies.
- Signed release builds for each platform.


## License

Dual-licensed under MIT or Apache-2.0, see [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
