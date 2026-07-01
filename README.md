# mmidecy

mmidecy is a lightweight native IDE written in Rust. The name is a play on
`mmdmcy`, and the project is intended for an open source GitHub release at
`mmdmcy/mmidecy`.

The first milestone focuses on the fast daily loop:

- open a project folder
- edit text files
- run the active file from a top-right button or `Ctrl/Cmd+Enter`
- toggle a built-in command terminal with `Ctrl/Cmd+Shift+T`
- inspect JSON, CSV, notebooks, and package manifests without leaving the app

## Stack

- Rust workspace
- `eframe`/`egui` for the native desktop UI
- `mmidecy-core` for runner detection, data previews, and package-safety policy
- `mmidecy-desktop` for the app shell

The app is intentionally not Electron, not Tauri, and not WebView based.

## Run Locally

```sh
cargo run -p mmidecy-desktop
```

## Checks

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Current Features

- Native dark UI
- Folder picker and project file list
- Text editor with save support
- One-click run recipes for common installed local tools:
  Python, Rust, JavaScript, TypeScript, Go, C, C++, Java, C#, PHP, Ruby, Lua,
  shell, PowerShell, R, Julia, Make, and Jupyter notebooks
- Built-in command terminal panel
- JSON validate/format tools
- CSV preview with delimiter detection and type coloring
- Notebook overview for `.ipynb` files
- Package safety overview for Cargo, npm, Python requirements, and Go modules
- Default package upgrade policy of no auto-upgrades and a 14-day minimum age gate

## Privacy And Publishing

This repository is public-safe by default. Do not commit private notes, local
runtime state, credentials, tokens, databases, logs, or machine-specific setup.
Local agent instructions are intentionally ignored through `.gitignore`.

## Roadmap

- Full file tree with folders and search
- Async runner output so long-running commands do not block the UI
- Proper PTY-backed terminal
- Rich syntax highlighting and language-aware editor features
- Native notebook cell editing and execution through local Jupyter kernels
- Deeper dependency lockfile and hash-policy support
- Signed cross-platform release builds
