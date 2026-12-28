---
type: Reference
title: Languages and model packs
description: The thirteen languages Kaapi understands, which pack each lives in, and how big each download is.
tags: [languages, models, reference]
status: stable
x-kaapi-audience: everyone
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
sources:
  - id: tinyasr
    resource: https://github.com/dkaraush/tinyasr
    title: tinyasr speech recognition engine
  - id: tinyasr-models
    resource: https://huggingface.co/TelegramMessenger/TinyASR
    title: TinyASR model files on Hugging Face
---

# Languages

Kaapi's recognition comes from tinyasr,[^tinyasr] whose models are grouped into **packs**. One pack covers several related languages, and you download a pack once.[^tinyasr-models]

| Language | Script sample | Code | Pack | Size | Comes with the installer |
|---|---|---|---|---|---|
| Kannada | ಕನ್ನಡ | `kn` | `ta-te-kn-ml` | 37 MB | ✅ |
| Telugu | తెలుగు | `te` | `ta-te-kn-ml` | 37 MB | ✅ |
| Tamil | தமிழ் | `ta` | `ta-te-kn-ml` | 37 MB | ✅ |
| Malayalam | മലയാളം | `ml` | `ta-te-kn-ml` | 37 MB | ✅ |
| Hindi | हिन्दी | `hi` | `hi-mr-ur` | 30 MB | download once |
| Marathi | मराठी | `mr` | `hi-mr-ur` | 30 MB | download once |
| Urdu | اردو | `ur` | `hi-mr-ur` | 30 MB | download once |
| Bengali | বাংলা | `bn` | `bn` | 34 MB | download once |
| Gujarati | ગુજરાતી | `gu` | `gu-bn-pa-si-or-as` | 37 MB | download once |
| Punjabi | ਪੰਜਾਬੀ | `pa` | `gu-bn-pa-si-or-as` | 37 MB | download once |
| Odia | ଓଡ଼ିଆ | `or` | `gu-bn-pa-si-or-as` | 37 MB | download once |
| Assamese | অসমীয়া | `as` | `gu-bn-pa-si-or-as` | 37 MB | download once |
| English | English | `en` | `en-es-it-pt` | 31 MB | download once |

Sizes are the unpacked model files on disk.

# How a pack gets onto your computer

```mermaid
flowchart TD
    S[You pick a language] --> I{Pack already<br/>on this computer?}
    I -- "yes (bundled or downloaded before)" --> L[Load it: about a second]
    I -- no --> D[Download from Hugging Face<br/>~30-37 MB, once]
    D --> U[Unpack and check size]
    U --> L
    L --> R[✅ Ready, fully offline from now on]
```

# How well it works

On test sentences recorded by synthetic voices, Kannada, Telugu and Tamil came back word for word, about 25 times faster than real time on an ordinary 4-core processor. Real voices, accents, background noise and English words lower that. Treat it as a fast first draft you glance over.

[^tinyasr]: tinyasr speech recognition engine
[^tinyasr-models]: TinyASR model files on Hugging Face
