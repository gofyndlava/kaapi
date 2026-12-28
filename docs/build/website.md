---
type: Guide
title: The website
description: How the download site is built, themed and deployed to GitHub Pages.
tags: [website, contributors]
resource: https://gofyndlava.github.io/kaapi
status: stable
x-kaapi-audience: contributors
generated: { by: claude/opus-5.5, at: 2026-12-28T15:30:00Z }
---

# How it's put together

```mermaid
flowchart LR
    SRC["site/src/*.html<br/>site/src/base.css"] --> BUILD[scripts/build-site.py]
    FONTS[Anek fonts<br/>Ek Type, SIL OFL] --> BUILD
    BUILD --> OUT["site/index.html, privacy.html, 404.html<br/>favicon.svg, apple-touch-icon.png, og.png"]
    OUT --> PAGES[pages.yml → GitHub Pages]
    PAGES --> LIVE[gofyndlava.github.io/kaapi]
    API[(GitHub releases API)] -. "visitor's browser" .-> LIVE
```

- **Edit** `site/src/`, never `site/*.html` directly.
- **Build** with `python3 scripts/build-site.py` (needs `pip install fonttools brotli pillow`). It fills in the repository name, injects shared CSS, subsets and inlines the fonts so Indian scripts render identically everywhere, and draws the icons and share image.
- **Deploy** happens on every push to `main` that touches `site/` (or Actions → pages → Run workflow). The workflow uploads in one job and deploys in the next; deploying in the same job raced GitHub's artifact API and failed with *No artifacts named "github-pages"*.

# Downloads

The page asks GitHub for the newest published (non-draft) release, pre-releases included,, matches files by name, and highlights the visitor's own system. Before any release exists, every row links to the releases page.

| Row | Matches |
|---|---|
| Mac (Apple chip or Intel) | `*universal.dmg` (falls back to `*aarch64.dmg` / `*x64.dmg`) |
| Windows | `*x64-setup.exe` |
| Windows MSI | `*.msi` |
| Linux AppImage / .deb / .rpm | `*.AppImage` / `*.deb` / `*.rpm` |

# Look and voice

See the [brand guide](../project/brand.md).
