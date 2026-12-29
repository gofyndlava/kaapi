#!/usr/bin/env python3
"""Build the website in site/ from site/src/.

- Injects site/src/base.css into every page.
- Fills {{REPO}}, {{GH}} and {{SITE}} from REPO below.
- Self-hosts the fonts: subsets each one to the characters a page uses and inlines it as woff2,
  so pages make no font requests and the Indian scripts look the same everywhere.
    "Kaapi Sans"  = Inter (Latin) + Noto Sans / Noto Naskh for each Indian script
    "Kaapi Serif" = Fraunces italic
  All SIL Open Font License 1.1. They come from Fontsource's npm packages (pinned below),
  downloaded once into .cache/fonts.
- Draws favicon.svg, apple-touch-icon.png and og.png (the social share image).

Needs: pip install fonttools brotli pillow   (Pillow with raqm for the share image)
Usage: python3 scripts/build-site.py
"""
import base64, io, pathlib, tarfile, urllib.request
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

REPO = "imlava/kaapi"          # GitHub owner/repo
OWNER, NAME = REPO.split("/")
GH = f"https://github.com/{REPO}"
SITE = f"https://{OWNER}.github.io/{NAME}"

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC, OUT = ROOT / "site/src", ROOT / "site"
CACHE = ROOT / ".cache/fonts"
NPM = "https://registry.npmjs.org/@fontsource-variable/{pkg}/-/{pkg}-{ver}.tgz"

# key: (family, npm package, version, subset, style, weight range kept)
FONTS = {
    "inter":      ("Kaapi Sans",  "inter",                "6.0.1", "latin",      "normal", (400, 800)),
    "fraunces":   ("Kaapi Serif", "fraunces",             "6.0.2", "latin",      "italic", (400, 600)),
    "devanagari": ("Kaapi Sans",  "noto-sans-devanagari", "6.0.0", "devanagari", "normal", (400, 700)),
    "kannada":    ("Kaapi Sans",  "noto-sans-kannada",    "6.0.0", "kannada",    "normal", (400, 700)),
    "telugu":     ("Kaapi Sans",  "noto-sans-telugu",     "6.0.0", "telugu",     "normal", (400, 700)),
    "tamil":      ("Kaapi Sans",  "noto-sans-tamil",      "6.0.0", "tamil",      "normal", (400, 700)),
    "malayalam":  ("Kaapi Sans",  "noto-sans-malayalam",  "6.0.0", "malayalam",  "normal", (400, 700)),
    "bengali":    ("Kaapi Sans",  "noto-sans-bengali",    "6.0.0", "bengali",    "normal", (400, 700)),
    "gujarati":   ("Kaapi Sans",  "noto-sans-gujarati",   "6.0.0", "gujarati",   "normal", (400, 700)),
    "gurmukhi":   ("Kaapi Sans",  "noto-sans-gurmukhi",   "6.0.0", "gurmukhi",   "normal", (400, 700)),
    "oriya":      ("Kaapi Sans",  "noto-sans-oriya",      "6.0.0", "oriya",      "normal", (400, 700)),
    "arabic":     ("Kaapi Sans",  "noto-naskh-arabic",    "6.0.0", "arabic",     "normal", (400, 700)),
}
JOINERS = "\u200c\u200d\u25cc"
ESPRESSO, CREAM, GOLD, CARAMEL = (24, 19, 16), (246, 241, 231), (234, 179, 8), (200, 125, 50)


def font_file(key):
    """Plain TTF of one font in the cache (downloaded and unpacked from npm the first time)."""
    family, pkg, ver, sub, style, _ = FONTS[key]
    CACHE.mkdir(parents=True, exist_ok=True)
    p = CACHE / f"{pkg}-{ver}-{sub}-{style}.ttf"
    if not p.exists():
        print("downloading", pkg, ver)
        data = urllib.request.urlopen(NPM.format(pkg=pkg, ver=ver), timeout=60).read()
        with tarfile.open(fileobj=io.BytesIO(data)) as t:
            woff2 = t.extractfile(f"package/files/{pkg}-{sub}-wght-{style}.woff2").read()
        f = TTFont(io.BytesIO(woff2)); f.flavor = None; f.save(p)
    return p


def ranges(cps):
    out, cps = [], sorted(cps)
    for c in cps:
        if out and c == out[-1][1] + 1: out[-1][1] = c
        else: out.append([c, c])
    return ",".join(f"U+{a:04X}" if a == b else f"U+{a:04X}-{b:04X}" for a, b in out)


_face_cache = {}
def faces_for(chars):
    """@font-face rules for the characters in a page; each face covers only what it actually has."""
    out, claimed = [], {}
    for key, (family, pkg, ver, sub, style, (lo, hi)) in FONTS.items():
        path = font_file(key)
        cmap = TTFont(path, lazy=True).getBestCmap()
        indic = key not in ("inter", "fraunces")
        want = {ord(c) for c in chars if ord(c) in cmap and ord(c) >= 0x20}
        if indic:
            want = {c for c in want if c > 0x2FF and chr(c) not in JOINERS}   # leave Latin to Inter
            want -= claimed.setdefault(family, set())   # shared marks (danda) go to the first script that has them
            if not want: continue
            want |= {ord(c) for c in JOINERS if ord(c) in cmap}
        else:
            want = {c for c in want if chr(c) not in JOINERS}
        claimed.setdefault(family, set()).update(want)
        k = (key, frozenset(want))
        if k not in _face_cache:
            opts = subset.Options(); opts.flavor = "woff2"; opts.name_IDs = []; opts.layout_features = ["*"]
            f = TTFont(path)
            s = subset.Subsetter(opts); s.populate(unicodes=want); s.subset(f)
            axes = {a.axisTag: a for a in f["fvar"].axes} if "fvar" in f else {}
            if "wght" in axes:
                f = instancer.instantiateVariableFont(f, {"wght": (max(lo, axes["wght"].minValue), min(hi, axes["wght"].maxValue))})
            buf = io.BytesIO(); f.flavor = "woff2"; f.save(buf)
            data = base64.b64encode(buf.getvalue()).decode()
            _face_cache[k] = (
                f'@font-face{{font-family:"{family}";src:url(data:font/woff2;base64,{data}) format("woff2");'
                f'font-style:{style};font-weight:{lo} {hi};font-display:swap;unicode-range:{ranges(want)};}}',
                len(buf.getvalue()))
        out.append(_face_cache[k])
    return out


def build_pages():
    base = (SRC / "base.css").read_text(encoding="utf-8")
    for page in sorted(SRC.glob("*.html")):
        html = page.read_text(encoding="utf-8")
        html = html.replace("{{REPO}}", REPO).replace("{{GH}}", GH).replace("{{SITE}}", SITE)
        faces = faces_for(set(html))
        html = html.replace("/*BASE*/", base).replace(
            "/*FONTS*/", "/* Inter, Fraunces and Noto (SIL Open Font License 1.1), subset for this page */\n" + "\n".join(f for f, _ in faces))
        (OUT / page.name).write_text(html, encoding="utf-8")
        print(f"{page.name:14s} {len(html) / 1024:5.0f} KB  (fonts {sum(n for _, n in faces) / 1024:.0f} KB)")


def build_images():
    (OUT / "favicon.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
        '<rect width="64" height="64" rx="16" fill="#181310"/>'
        '<path d="M23 17v30M23 34l15-17M28 29l12 18" fill="none" stroke="#EAB308" stroke-width="6.5" stroke-linecap="round" stroke-linejoin="round"/>'
        '</svg>\n', encoding="utf-8")
    try:
        from PIL import Image, ImageDraw, ImageFont, features
    except ImportError:
        print("Pillow missing: skipped og.png and apple-touch-icon.png"); return
    raqm = features.check("raqm")

    def face(key, size, weight=700):
        f = ImageFont.truetype(str(font_file(key)), size, layout_engine=ImageFont.Layout.RAQM if raqm else None)
        try: f.set_variation_by_axes([weight])
        except Exception: pass
        return f

    # apple touch icon: espresso tile, gold Kannada "ka" (the site's brand mark)
    im = Image.new("RGB", (180, 180), ESPRESSO); d = ImageDraw.Draw(im)
    if raqm: d.text((90, 84), "ಕ", font=face("kannada", 118, 700), fill=GOLD, anchor="mm")
    else: d.text((90, 90), "K", font=face("inter", 110, 800), fill=GOLD, anchor="mm")
    im.save(OUT / "apple-touch-icon.png")

    # social share image, 1200 x 630
    W, H = 1200, 630
    im = Image.new("RGB", (W, H), CREAM); d = ImageDraw.Draw(im)
    d.ellipse([820, -180, 1380, 380], fill=(240, 222, 170))
    d.rounded_rectangle([60, 60, W - 60, H - 60], radius=36, fill=(255, 253, 249), outline=ESPRESSO, width=4)
    d.rounded_rectangle([108, 112, 188, 192], radius=24, fill=ESPRESSO)
    if raqm: d.text((148, 148), "ಕ", font=face("kannada", 56), fill=GOLD, anchor="mm")
    d.text((212, 152), "Kaapi", font=face("inter", 52, 800), fill=ESPRESSO, anchor="lm")
    d.text((108, 250), "Speak your language,", font=face("inter", 70, 800), fill=ESPRESSO)
    d.text((108, 340), "Kaapi types it.", font=face("fraunces", 78, 500), fill=CARAMEL)
    x = 108
    if raqm:
        for key, word in (("kannada", "ಕಾಫಿ"), ("telugu", "కాఫీ"), ("tamil", "காபி"), ("devanagari", "काफ़ी")):
            fnt = face(key, 40, 600)
            d.text((x, 485), word, font=fnt, fill=ESPRESSO, anchor="ls")
            x += d.textlength(word, font=fnt) + 36
    d.text((W - 108, 485), "Offline • Free • Open source", font=face("inter", 28, 600), fill=(94, 83, 74), anchor="rs")
    im.save(OUT / "og.png", optimize=True)
    print("images: favicon.svg, apple-touch-icon.png, og.png")


if __name__ == "__main__":
    build_pages()
    build_images()
