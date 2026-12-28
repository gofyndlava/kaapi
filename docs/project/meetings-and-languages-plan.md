---
type: Product Spec
title: Meetings and all Indian languages — plan
description: What Granola and Hex Meetings offer, what Kaapi will match, what it will do differently, and how it reaches all 22 scheduled Indian languages.
tags: [roadmap, meetings, languages, spec]
status: draft
x-kaapi-audience: everyone
generated: { by: claude/opus-5.5, at: 2026-12-28T16:30:00Z }
stale_after: 2027-03-31T00:00:00Z
sources:
  - id: granola
    resource: https://www.granola.ai/
    title: Granola, the AI notepad for meetings
    last_modified: 2026-11-30T00:00:00Z
  - id: granola-updates
    resource: https://www.granola.ai/updates
    title: Granola product updates
  - id: hex-meetings
    resource: https://anoma.ly/hex/meetings/
    title: Hex Meetings, local meeting transcription with no bot
  - id: hex-repo
    resource: https://github.com/anomalyco/hex
    title: anomalyco/hex (MIT)
  - id: indicconformer
    resource: https://huggingface.co/ai4bharat/indic-conformer-600m-multilingual
    title: AI4Bharat IndicConformer 600M multilingual (MIT, 22 languages)
  - id: gemma4
    resource: https://huggingface.co/blog/daya-shankar/open-source-llm-models-to-run-locally
    title: Open-weight LLMs to run locally in 2026
---

# The goal

Kaapi becomes the meeting notepad and dictation tool for people who work in Indian languages: record any call without a bot, get a transcript and notes in the language people actually spoke, and keep everything on your own computer.

Neither reference product does this today. Granola[^granola] and Hex Meetings[^hex-meetings] both transcribe well in English and a handful of global languages, but not across India's 22 scheduled languages.

# Feature parity matrix

✅ shipped · 🟡 partial · ⛔ not offered · Phase = when Kaapi gets it

| Capability | Granola | Hex Meetings | Kaapi today | Kaapi plan |
|---|---|---|---|---|
| **Dictation** (hold key, speak, paste) | 🟡 voice typing on free plan | ✅ | ✅ 13 languages | ✅ keep |
| Records calls **without a bot** | ✅ | ✅ | ⛔ | Phase 1 |
| Captures **your mic and the other side** separately ("You" / "Them") | ✅ | ✅ | ⛔ | Phase 1 |
| Works with Zoom, Meet, Teams, Slack huddles, in person | ✅ | ✅ | ⛔ | Phase 1 |
| **Detects a call** and offers to record | ✅ | ✅ macOS | ⛔ | Phase 2 |
| Live transcript while the call runs | ✅ | ✅ | ⛔ | Phase 1 |
| Pause / mute from the recording pill | ✅ | ✅ macOS | ⛔ | Phase 1 |
| **Indian languages in meetings** | ⛔ | ⛔ | — | Phase 1 (13), Phase 3 (all 22) |
| Re-transcribe a meeting in another language | ⛔ | ✅ | ⛔ | Phase 2 |
| **Your notes + AI-enhanced notes** (yours in black, AI in grey) | ✅ | ⛔ | ⛔ | Phase 2 |
| Title and summary | ✅ cloud | 🟡 Apple Intelligence or own model | ⛔ | Phase 2, on-device |
| Action items, decisions, follow-up email draft | ✅ Recipes | ⛔ | ⛔ | Phase 2 |
| Note **templates** (1:1, standup, sales, interview…) | ✅ 29 | ⛔ | ⛔ | Phase 2 |
| Speaker labels beyond You / Them | ✅ Meet, Zoom, Teams | ⛔ | ⛔ | Phase 3 |
| **Chat with your meetings**, with citations | ✅ | ⛔ (via MCP) | ⛔ | Phase 3, on-device |
| Export Markdown, SRT, VTT | 🟡 | ✅ | ⛔ | Phase 1 |
| Meetings saved as plain Markdown files you own | ⛔ | ✅ | ⛔ | Phase 1 |
| Retention (24 h / 7 d / 30 d / forever) | 🟡 30 days on free | ✅ | ⛔ | Phase 1 |
| Tags, search across meetings | ✅ | ✅ tags | ⛔ | Phase 2 |
| **MCP server** so Claude, Cursor etc. can read meetings | ✅ | ✅ read-only, local | ⛔ | Phase 2 |
| Calendar context, pre-meeting brief | ✅ | ⛔ | ⛔ | Phase 3, local calendar only |
| Team folders, sharing | ✅ | ⛔ | ⛔ | Not planned: Kaapi has no server. Share the Markdown file. |
| CRM / Notion / Slack / Zapier integrations | ✅ | ⛔ | ⛔ | Via MCP and Markdown, not hosted integrations |
| iOS, Android, Apple Watch | ✅ | ⛔ | ⛔ | Later, separate project |
| Audio deleted after transcription | ✅ | 🟡 kept for re-transcription, then expires | — | User choice, default delete after 7 days |
| Price | Free tier, then $14–35/user/month | Free, MIT | Free, GPL v3 | Free forever |
| Where AI runs | Cloud | On device | On device | On device; optional own API key |

Facts about Granola come from its site and update log;[^granola][^granola-updates] facts about Hex from its meetings page and repository.[^hex-meetings][^hex-repo]

# What Kaapi does differently, on purpose

1. **Indian languages first**, including transcripts that stay in the speaker's script.
2. **Nothing leaves the computer** by default: no account, no server, no team cloud. That rules out hosted sharing and CRM sync; Markdown files and an MCP server cover those needs locally.
3. **Free and open** (GPL v3), like Hex, unlike Granola.

# How a meeting will flow

```mermaid
sequenceDiagram
    actor You
    participant K as Kaapi
    participant Mic as Your mic
    participant Sys as Call audio (system)
    participant ASR as Speech engine
    participant LLM as On-device notes model
    participant Disk as Meetings folder (Markdown)

    K-->>You: "Zoom call detected. Record?"
    You->>K: Record
    par two tracks
        Mic->>K: "You" track
        Sys->>K: "Them" track
    end
    loop every few seconds
        K->>ASR: new audio, chosen language
        ASR-->>K: live transcript lines
    end
    You->>K: type rough notes in the notepad
    You->>K: End meeting
    K->>LLM: transcript + your notes + template
    LLM-->>K: title, summary, decisions, action items
    K->>Disk: meeting.md (+ optional audio, SRT, VTT)
    K-->>You: enhanced notes: yours in black, AI in grey
```

# Building blocks

```mermaid
flowchart TB
    subgraph Capture
        MIC[Mic track] 
        SYS[System audio track<br/>macOS: Core Audio tap / ScreenCaptureKit<br/>Windows: WASAPI loopback<br/>Linux: PipeWire monitor]
        DET[Call detector<br/>mic in use by Zoom, Teams, Meet tab…]
    end
    subgraph Understand
        TINY[tinyasr<br/>13 languages, 37 MB packs, fast]
        INDIC[IndicConformer<br/>all 22 scheduled languages]
        VAD[Voice activity + speaker turns]
    end
    subgraph Write
        NOTES[Notepad editor]
        LLM[On-device LLM<br/>llama.cpp, Gemma 4 class model]
        TPL[Templates]
    end
    subgraph Keep
        MD[Markdown files with frontmatter]
        IDX[Local search index]
        MCP[MCP server, read-only]
        RET[Retention + export]
    end
    MIC & SYS --> VAD --> TINY & INDIC --> NOTES
    DET --> MIC
    NOTES --> LLM
    TPL --> LLM
    LLM --> MD --> IDX --> MCP
    MD --> RET
```

# Reaching all 22 scheduled languages

tinyasr covers 12 Indian languages plus English. The other 10 scheduled languages need a second engine. AI4Bharat's IndicConformer is MIT licensed, covers all 22, and ships as ONNX, which Kaapi can run with ONNX Runtime from Rust.[^indicconformer] Its model card now points to a newer Indic-Transcribe model whose licence still needs checking.

| Language | tinyasr today | With IndicConformer |
|---|---|---|
| Assamese, Bengali, Gujarati, Hindi, Kannada, Malayalam, Marathi, Odia, Punjabi, Tamil, Telugu, Urdu | ✅ | ✅ |
| Bodo, Dogri, Kashmiri, Konkani, Maithili, Manipuri, Nepali, Sanskrit, Santali, Sindhi | ⛔ | ✅ |

Plan: keep tinyasr as the fast default for dictation, add IndicConformer as an optional larger download used for the extra languages and, where it's more accurate, for long meetings. Each language shows which engine it uses and its download size before you download it.

# On-device notes model

Summaries and chat need a language model. To keep the "nothing leaves your computer" promise, Kaapi will run one locally through llama.cpp. Gemma 4 small variants (Apache 2.0, 140+ languages) are the first candidates; anything chosen must be tested on real Kannada, Telugu and Tamil meetings before it ships, because listing a language isn't the same as handling it well.[^gemma4] People who prefer can plug in their own API key instead.

# Phases

| Phase | Ships | Done when |
|---|---|---|
| **1 · Record** | Meetings tab, mic + system audio, live transcript in 13 languages, pause/mute, Markdown/SRT/VTT export, retention | A 30 minute Kannada Zoom call produces a correct two-track transcript on macOS, Windows and Linux |
| **2 · Notes** | Notepad, on-device summary and action items, templates, call detection, tags, search, re-transcribe, MCP server | Enhanced notes are useful for 4 out of 5 test meetings in three languages |
| **3 · All of India** | IndicConformer for all 22 languages, speaker labels, chat across meetings, calendar brief | Every scheduled language passes the speech test suite |

# Open questions

- System audio on macOS needs Screen Recording permission or a Core Audio tap (macOS 14.2+). Which minimum macOS do we accept for meetings?
- Model sizes: the notes model and IndicConformer are much larger than tinyasr's 37 MB packs. Download on demand only.
- Code-mixed speech (Kannada with English words) is common in real meetings and is still weak in every open model we know of.

[^granola]: Granola, the AI notepad for meetings
[^granola-updates]: Granola product updates
[^hex-meetings]: Hex Meetings, local meeting transcription with no bot
[^hex-repo]: anomalyco/hex (MIT)
[^indicconformer]: AI4Bharat IndicConformer 600M multilingual (MIT, 22 languages)
[^gemma4]: Open-weight LLMs to run locally in 2026
