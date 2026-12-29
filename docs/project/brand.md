---
type: Style Guide
title: Brand and voice
description: The coffee-house look, colours, type and writing voice used across the website, app and docs.
tags: [brand, design, writing]
status: stable
x-kaapi-audience: contributors
generated: { by: claude/opus-5.5, at: 2026-12-29T12:00:00Z }
sources:
  - id: inter
    resource: https://github.com/rsms/inter
    title: Inter typeface by Rasmus Andersson (SIL OFL)
  - id: fraunces
    resource: https://github.com/undercasetype/Fraunces
    title: Fraunces typeface by Undercase Type (SIL OFL)
  - id: noto
    resource: https://github.com/notofonts
    title: Noto fonts by Google (SIL OFL)
---

# The idea

**A south Indian coffee house.** Kaapi is filter coffee: dark espresso, steamed cream, a caramel pour. The site reads like a calm, well-made menu. The brand mark is the Kannada letter ಕ in gold on an espresso tile. Every language is written in its own script, never transliterated, which says *your language belongs here* without a word of marketing.

# Colours

| Name | Hex | Use |
|---|---|---|
| Espresso | `#181310` | Text, buttons, the brand tile, hard shadows |
| Steamed cream | `#F6F1E7` | Page background |
| Linen | `#FFFDF9` | Cards |
| Caramel | `#C87D32` | Serif accents, step labels, focus ring |
| Gold | `#EAB308` | The main download button, the brand letter, highlights |
| Vermilion | `#C93B2B` | Recording only |
| Muted | `#5E534A` | Secondary text |

One gold button per screen. Soft warm glows sit behind content only, never on it.

# Type

- **Kaapi Sans**: Inter for Latin, with Noto Sans (and Noto Naskh for Urdu) for each Indian script, joined into one family so mixed-script lines look even.[^inter][^noto]
- **Kaapi Serif**: Fraunces italic, for the one or two accent words in a heading.[^fraunces]

All are self-hosted and inlined by `scripts/build-site.py`; the site contacts no font service.

# Voice

| Do | Don't |
|---|---|
| "Hold the shortcut and talk." | "Unlock effortless voice productivity!" |
| "Copied — paste with ⌘V" | "Oops! Something went wrong 😅" |
| Say what Kaapi can't do yet | Promise accuracy numbers we haven't measured |
| Name real apps people use | Invent customers or testimonials |

Sentence case. No exclamation marks. Short sentences.

[^inter]: Inter typeface by Rasmus Andersson (SIL OFL)
[^fraunces]: Fraunces typeface by Undercase Type (SIL OFL)
[^noto]: Noto fonts by Google (SIL OFL)
