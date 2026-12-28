---
type: Decision
title: "0001 · Build on Tauri, not Swift"
description: Why Kaapi moved from a macOS-only Swift prototype to a cross-platform Tauri 2 app.
tags: [decision, architecture]
status: stable
x-kaapi-decision-status: accepted
x-kaapi-decided: 2026-12-27
generated: { by: claude/opus-5.5, at: 2026-12-28T18:00:00Z }
sources:
  - id: handy
    resource: https://github.com/cjpais/Handy
    title: Handy, an open source Tauri dictation app
---

# Context

The first Kaapi was a Swift app for macOS (now in `legacy/`). People asked for Windows and Linux, and for installers like other open source dictation apps.

# Options

| Option | For | Against |
|---|---|---|
| Keep Swift, port separately | Native feel on Mac | Three codebases to maintain |
| Fork Handy[^handy] | Mature, cross-platform | Large, built around a different speech engine |
| **New Tauri 2 app + a UI-free Rust core** | One codebase, small, tinyasr is Rust already | Some platform code to write ourselves |

# Decision

A lean Tauri 2 app (`src-tauri`) over a separate, fully tested core crate (`crates/kaapi-core`). Plain HTML settings window with no build step.

# Consequences

- One codebase ships `.dmg`, `.exe/.msi`, `.AppImage/.deb/.rpm` from one GitHub Actions workflow.
- The speech pipeline can be tested in CI without a desktop.
- Platform quirks (paste, permissions, system audio) live in small, isolated modules.

[^handy]: Handy, an open source Tauri dictation app
