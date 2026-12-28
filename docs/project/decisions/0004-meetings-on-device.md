---
type: Decision
title: "0004 · Meetings stay on the device"
description: Meetings record without a bot, keep files locally, and run AI notes on-device by default with an optional own API key.
tags: [decision, meetings, privacy]
status: stable
x-kaapi-decision-status: accepted
x-kaapi-decided: 2026-12-28
x-kaapi-decided-by: human:gofyndlava
generated: { by: claude/opus-5.5, at: 2026-12-28T18:00:00Z }
---

# Context

The goal is to match Granola and Hex Meetings for Indian languages. Granola runs its AI in the cloud; Hex runs locally. Kaapi's promise so far is that nothing leaves your computer.

# Decision

- **Recording** captures your mic and the system audio locally. No bot, no server.
- **Files** are plain Markdown, SRT and VTT in a folder you own, with a retention setting. No audio is kept.
- **AI notes** run on-device by default through llama.cpp. People can optionally add their own API key.
- **Languages**: tinyasr first, with AI4Bharat IndicConformer as an optional download for all 22 scheduled languages.
- **Order**: record first (all three platforms), notes second, full language coverage third.

# Consequences

No hosted sharing, CRM sync or team folders; Markdown and an MCP server cover those needs locally. The notes model is a multi-gigabyte optional download.
