# Contributing to Kaapi

Thank you for helping. Kaapi gets better fastest when people who speak these languages use it and tell us what goes wrong.

## Ways to help

| You have… | Do this |
|---|---|
| Five minutes | Dictate a few sentences in your language and file a [wrong words report](https://github.com/gofyndlava/kaapi/issues/new?template=wrong-words.yml) for anything off |
| A bug | Open a [bug report](https://github.com/gofyndlava/kaapi/issues/new?template=bug.yml) with your OS, Kaapi version and the log lines |
| An idea | Start with a [feature request](https://github.com/gofyndlava/kaapi/issues/new?template=feature.yml) so we can agree on the shape first |
| Code or docs | Read on |

## Making a change

1. Read [build from source](docs/build/build-from-source.md) and the [architecture](docs/how-it-works/architecture.md).
2. Keep `crates/kaapi-core` free of UI and OS calls; that's what makes it testable everywhere.
3. Run the checks:

   ```bash
   cargo test -p kaapi-core                     # unit tests
   cargo check -p kaapi --all-targets           # the app compiles
   (cd tests/ui && npm install && node ui.test.js)
   python3 scripts/check-docs.py                # docs are valid OKF, links resolve
   (cd tests/docs && npm install && node check-diagrams.mjs)
   ```

4. Add a line under *Unreleased* in [CHANGELOG.md](CHANGELOG.md) if people using Kaapi would notice the change.
5. Open a pull request. Small and focused beats big and sweeping.

## Docs

Docs live in [`docs/`](docs/index.md) as an [OKF](https://github.com/GoogleCloudPlatform/knowledge-catalog/blob/main/okf/SPEC.md) bundle. Every page starts with a short YAML header:

```yaml
---
type: Guide                 # required: Guide, Reference, Playbook, Explanation, Decision, …
title: Install on Windows
description: One sentence that says what the page is for.
tags: [install, windows]
status: stable              # draft | stable | deprecated
generated: { by: human:yourname, at: 2026-12-28T10:00:00Z }
---
```

Write in plain, short sentences. Link with relative paths. Diagrams are Mermaid. See the [brand and voice guide](docs/project/brand.md).

## Licence

By contributing you agree your work is released under the [GNU GPL v3](LICENSE), like the rest of Kaapi.

Please follow our [code of conduct](CODE_OF_CONDUCT.md).
