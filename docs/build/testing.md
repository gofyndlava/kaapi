---
type: Reference
title: Testing
description: The four test layers, what each proves, and how to run them locally.
tags: [testing, ci, contributors]
status: stable
x-kaapi-audience: contributors
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# Test layers

| Layer | Command | Proves | Runs in CI |
|---|---|---|---|
| Core unit tests | `cargo test -p kaapi-core` | Languages, model store (incl. corrupt downloads), resampling, tap/hold logic, settings, output cleaning | Every push |
| Real speech end to end | `cargo test -p kaapi-core --release --test e2e` | Kannada, Telugu and Tamil speech come back in the right script with low error | Every push |
| App type check | `cargo check -p kaapi --all-targets` | The desktop app compiles on macOS, Windows and Linux | Every push, 3 OSes |
| Settings UI | `cd tests/ui && npm i && node ui.test.js` | Checklist, shortcut recorder, language switch, downloads | Every push |
| Docs | `python3 scripts/check-docs.py` | Every doc is valid OKF and every internal link resolves | Every push |

# Real speech tests

```mermaid
flowchart LR
    TTS[edge-tts neural voices<br/>kn-IN, te-IN, ta-IN] --> WAV[16 kHz WAV]
    WAV --> E2E[e2e.rs]
    M[tinyasr packs] --> E2E
    E2E --> C1{Right script?}
    E2E --> C2{Character error<br/>rate under 60%?}
    E2E --> C3{Wrong language code<br/>gives a clean error?}
    E2E --> C4{Silence gives<br/>empty text?}
```

Locally, point the test at models and samples:

```bash
KAAPI_TEST_MODELS=/path/to/tinyasr/models \
KAAPI_TEST_SAMPLES=/path/to/samples \
cargo test -p kaapi-core --release --test e2e
```

Samples are `kn.wav`, `te.wav`, `ta.wav` (16 kHz mono). The CI workflow in `.github/workflows/ci.yml` shows how they're generated.

# What isn't automated yet

Microphone capture, the global shortcut, paste into other apps and the macOS permission flow need a real desktop session. Before a release, run the manual check in [releasing](releasing.md#manual-check).
