---
type: Decision
title: "0003 · Stable code signing to keep macOS permissions"
description: Why every Kaapi build should carry a stable signature, and the path from self-signed to notarized.
tags: [decision, signing, macos]
status: stable
x-kaapi-decision-status: accepted
x-kaapi-decided: 2026-12-27
generated: { by: claude/opus-5.5, at: 2026-12-28T18:00:00Z }
---

# Context

The Swift prototype put text in history but never pasted it. The cause: an ad-hoc signature changes on every build, so macOS's Accessibility grant pointed at an old build. See [permissions on macOS](../../help/permissions-macos.md).

# Decision

1. Local builds sign with a stable identity (`scripts/macos-local-signing.sh`, or an Apple Development certificate).
2. Release builds use Developer ID and notarization as soon as an Apple Developer account is available; until then they're ad-hoc and labelled *early preview*.
3. When paste fails, Kaapi always falls back to copying, and says so.

# Consequences

Contributors keep their permissions across rebuilds. Users of early previews may need to re-grant Accessibility after updating; the docs and the app say how.
