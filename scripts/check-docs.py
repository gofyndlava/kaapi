#!/usr/bin/env python3
"""Check the docs/ OKF bundle and every Markdown link in the repository.

OKF v0.2 conformance (https://github.com/GoogleCloudPlatform/knowledge-catalog/blob/main/okf/SPEC.md):
  * every non-reserved .md in docs/ starts with YAML frontmatter that has a non-empty `type`
  * index.md files have no frontmatter (the bundle root may carry only `okf_version`)
  * log.md date headings are ISO YYYY-MM-DD, newest first
  * `generated` / `verified` actors and timestamps follow the spec's shapes when present
Repository-wide:
  * relative links to files and #anchors resolve (GitHub heading slugs)

Usage: python3 scripts/check-docs.py        (needs PyYAML: pip install pyyaml)
"""
import os, re, sys, unicodedata, urllib.parse
import yaml

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DOCS = os.path.join(ROOT, "docs")
SKIP = {".git", "node_modules", "target", ".cache", ".claude", "legacy"}
TS = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(Z|[+-]\d{2}:\d{2})$")
ACTOR = re.compile(r"^(human:|process:)\S+$|^[\w.-]+/[\w.-]+$")
errors = []


def err(path, msg):
    errors.append(f"{os.path.relpath(path, ROOT)}: {msg}")


def split_frontmatter(text):
    if not text.startswith("---\n"):
        return None, text
    end = text.find("\n---\n", 4)
    if end < 0:
        return None, text
    return text[4:end], text[end + 5:]


def slug(heading):
    h = re.sub(r"<[^>]+>", "", heading).strip().lower()
    h = re.sub(r"[`*_~\[\]()]", "", h)
    out = []
    for ch in h:
        cat = unicodedata.category(ch)
        if ch in " -":
            out.append("-" if ch == " " else ch)
        elif cat[0] in "LNM" or ch == "_":
            out.append(ch)
    return "".join(out)


def anchors(path, cache={}):
    if path not in cache:
        text = open(path, encoding="utf-8").read()
        _, body = split_frontmatter(text)
        body = re.sub(r"```.*?```", "", body, flags=re.S)
        seen, out = {}, set()
        for m in re.finditer(r"^#{1,6}\s+(.*?)\s*#*\s*$", body, re.M):
            s = slug(m.group(1))
            n = seen.get(s, 0)
            out.add(s if n == 0 else f"{s}-{n}")
            seen[s] = n + 1
        cache[path] = out
    return cache[path]


def check_trust(path, fm):
    g = fm.get("generated")
    if g is not None:
        if not isinstance(g, dict) or "by" not in g:
            err(path, "`generated` needs a `by` actor")
        else:
            if not ACTOR.match(str(g["by"])):
                err(path, f"`generated.by` is not an actor: {g['by']}")
            if "at" in g and not TS.match(str(g["at"]).replace(" ", "T").replace("+00:00", "Z")):
                err(path, f"`generated.at` is not ISO 8601 with offset: {g['at']}")
    v = fm.get("verified")
    if v is not None:
        for e in v if isinstance(v, list) else [v]:
            if not isinstance(e, dict) or "by" not in e or not ACTOR.match(str(e["by"])):
                err(path, f"bad `verified` entry: {e}")
    st = fm.get("status")
    if st is not None and st not in ("draft", "stable", "deprecated"):
        err(path, f"`status` must be draft, stable or deprecated, not {st}")


def check_okf():
    for dp, dns, fns in os.walk(DOCS):
        dns[:] = [d for d in dns if d not in SKIP]
        for f in fns:
            if not f.endswith(".md"):
                continue
            p = os.path.join(dp, f)
            text = open(p, encoding="utf-8").read()
            raw, body = split_frontmatter(text)
            if f == "index.md":
                if raw is not None:
                    fm = yaml.safe_load(raw) or {}
                    if dp != DOCS or set(fm) - {"okf_version"}:
                        err(p, "index.md may only carry `okf_version`, and only at the bundle root")
                if not re.search(r"^\* \[.+\]\(.+\)", body, re.M):
                    err(p, "index.md should list entries as `* [Title](link) - description`")
                continue
            if f == "log.md":
                dates = re.findall(r"^## (.+)$", body, re.M)
                for d in dates:
                    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", d.strip()):
                        err(p, f"log heading is not YYYY-MM-DD: {d}")
                if dates != sorted(dates, reverse=True):
                    err(p, "log entries must be newest first")
                continue
            if raw is None:
                err(p, "missing YAML frontmatter")
                continue
            try:
                fm = yaml.safe_load(raw) or {}
            except yaml.YAMLError as e:
                err(p, f"frontmatter is not valid YAML: {e}")
                continue
            if not str(fm.get("type", "")).strip():
                err(p, "frontmatter needs a non-empty `type`")
            for k in ("title", "description"):
                if not fm.get(k):
                    err(p, f"recommended field `{k}` is missing")
            check_trust(p, fm)
            ids = {s.get("id") for s in fm.get("sources", []) or [] if isinstance(s, dict)}
            for s in fm.get("sources", []) or []:
                if not isinstance(s, dict) or not s.get("resource"):
                    err(p, f"each source needs a `resource`: {s}")
            for label in set(re.findall(r"\[\^([^\]]+)\]", body)):
                if ids and label not in ids:
                    err(p, f"footnote [^{label}] has no matching `sources` id")


def check_links():
    for dp, dns, fns in os.walk(ROOT):
        dns[:] = [d for d in dns if d not in SKIP]
        for f in fns:
            if not f.endswith(".md"):
                continue
            p = os.path.join(dp, f)
            body = re.sub(r"```.*?```", "", open(p, encoding="utf-8").read(), flags=re.S)
            body = re.sub(r"`[^`\n]*`", "", body)
            for m in re.finditer(r"\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)", body):
                link = m.group(1)
                if re.match(r"^[a-z]+:", link) or link.startswith("mailto:"):
                    continue
                target, _, frag = link.partition("#")
                target = urllib.parse.unquote(target)
                tp = os.path.normpath(os.path.join(dp, target)) if target else p
                if target.startswith("/"):
                    err(p, f"absolute link breaks on GitHub, make it relative: {link}")
                    continue
                if not os.path.exists(tp):
                    err(p, f"broken link: {link}")
                    continue
                if frag and tp.endswith(".md") and frag not in anchors(tp):
                    err(p, f"missing anchor #{frag} in {os.path.relpath(tp, ROOT)}")


if __name__ == "__main__":
    check_okf()
    check_links()
    n = sum(1 for dp, dns, fns in os.walk(DOCS) for f in fns if f.endswith(".md"))
    if errors:
        print("\n".join(errors))
        print(f"\n{len(errors)} problem(s) in the docs")
        sys.exit(1)
    print(f"docs OK: {n} files in the OKF bundle, all links and anchors resolve")
