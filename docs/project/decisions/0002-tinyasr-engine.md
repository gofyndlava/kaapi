---
type: Decision
title: "0002 · tinyasr as the speech engine"
description: Why Kaapi uses tinyasr for dictation, and where a second engine fits.
tags: [decision, asr]
status: stable
x-kaapi-decision-status: accepted
x-kaapi-decided: 2026-12-27
generated: { by: claude/opus-5.5, at: 2026-12-28T18:00:00Z }
sources:
  - id: tinyasr
    resource: https://github.com/dkaraush/tinyasr
    title: tinyasr
---

# Context

Popular open source dictation apps run Whisper-family models. Those are large and weak on Kannada, Telugu and Tamil. tinyasr[^tinyasr] has small multilingual Indian packs and runs fast on a CPU.

# Decision

tinyasr for all dictation and the first meetings release, pinned to an exact commit. Kaapi is GPL v3 because tinyasr is.

# Consequences

- 37 MB covers four South Indian languages; transcription runs about 25× faster than real time on 4 cores.
- One language per recognition; code-mixing is weak.
- 10 of the 22 scheduled languages need a second engine: see [the meetings plan](../meetings-and-languages-plan.md#reaching-all-22-scheduled-languages).

[^tinyasr]: tinyasr
