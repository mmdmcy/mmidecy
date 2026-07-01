# Product Vision

mmidecy should feel like a small, fast IDE that makes common local development
workflows obvious without hiding how they work.

## Principles

- Native and lean first.
- Rust owns the core behavior.
- Use installed local tools; do not silently install runtimes or packages.
- Prefer clear security posture over magic package automation.
- Keep private project state local and out of source control.

## Target Platforms

- macOS
- Windows 10 and Windows 11
- Linux with a focus on Ubuntu, Debian, and Linux Mint

## First Useful Release

The first useful release should make editing and running a file feel immediate:
open a folder, open a file, press run, and see output in the app.

Notebook execution, full package-manager policy enforcement, and advanced editor
features should build on that foundation rather than delaying it.
