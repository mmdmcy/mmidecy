# Architecture

mmidecy is a Rust workspace with a native desktop shell and a reusable core
crate.

## Crates

- `mmidecy-core`: file runner detection, JSON and CSV helpers, package manifest
  inspection, upgrade-gate policy, and workspace file collection.
- `mmidecy-desktop`: `eframe`/`egui` application shell, file list, editor,
  terminal panel, run button, and inspector UI.

## Runtime Model

The desktop app never auto-installs runtimes. Runner detection looks for local
commands in `PATH`, builds a command for the active file, and shows missing tools
when no runner is available.

## Package Safety

Package safety is an overview layer, not a new package manager. It reads common
manifest files, flags floating requirements, computes local manifest hashes, and
uses a default 14-day minimum age gate for upgrade decisions.

## Follow-up Work

The first implementation runs commands synchronously and uses a simple command
terminal. The next architecture step is to move command execution into worker
threads and replace the command terminal with a PTY-backed terminal.
