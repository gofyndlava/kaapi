#!/usr/bin/env python3
"""Build the website in site/ from site/src/.

- Injects site/src/base.css into every page.
- Fills {{REPO}}, {{GH}} and {{SITE}} from REPO below.
- Subsets the Anek fonts (Ek Type, SIL OFL 1.1) to the characters each page uses and inlines them,
  so pages make no font requests and render the Indian scripts the same everywhere.
- Draws favicon.svg, apple-touch-icon.png and og.png (the social share image).

Needs: pip install fonttools brotli pillow   (Pillow with raqm for the share image)
Usage: python3 scripts/build-site.py          (downloads fonts once into .cache/fonts)
"""
import base64, io, pathlib, urllib.request
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

REPO = "gofyndlava/kaapi"          # GitHub owner/repo
OWNER, NAME = REPO.split("/")
GH = f"https://github.com/{REPO}"
SITE = f"https://{OWNER}.github.io/{NAME}"

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC, OUT = ROOT / "site/src", ROOT / "site"
CACHE = ROOT / ".cache/fonts"
BASE_URL = "https://raw.githubusercontent.com/google/fonts/main/ofl/{lo}/{name}%5Bwdth,wght%5D.ttf"
FONTS = {
    "Latin":      ("AnekLatin",      [(0x20, 0x7E), (0xA0, 0xFF), (0x2010, 0x2027), (0x2030, 0x203A), (0x20B9, 0x20B9), (0x2212, 0x2212)]),
    "Devanagari": ("AnekDevanagari", [(0x0900, 0x097F)]),
    "Kannada":    ("AnekKannada",    [(0x0C80, 0x0CFF)]),
    "Telugu":     ("AnekTelugu",     [(0x0C00, 0x0C7F)]),
    "Tamil":      ("AnekTamil",      [(0x0B80, 0x0BFF)]),
    "Malayalam":  ("AnekMalayalam",  [(0x0D00, 0x0D7F)]),
}
JOINERS = "\u200c\u200d\u25cc"
SIGNAL, INK = (245, 196, 0), (0, 0, 0)


def font_file(name):
    CACHE.mkdir(parents=True, exist_ok=True)
    p = CACHE / f"{name}.ttf"
    if not p.exists():
        print("downloading", name)
        urllib.request.urlretrieve(BASE_URL.format(lo=name.lower(), name=name), p)
    return p


_face_cache = {}
def faces_for(chars):
    out = []
    for script, (name, ranges) in FONTS.items():
        inr = lambda c: any(a <= ord(c) <= b for a, b in ranges)
        if script == "Latin":
            text = "".join(chr(c) for a, b in ranges for c in range(a, b + 1))
        else:
            text = "".join(sorted(c for c in chars if inr(c)))
            if not text:
                continue
            text += JOINERS
        key = (name, text)
        if key not in _face_cache:
            opts = subset.Options(); opts.flavor = "woff2"; opts.name_IDs = []
            f = TTFont(font_file(name))
            s = subset.Subsetter(opts); s.populate(text=text); s.subset(f)
            latin = script == "Latin"
            f = instancer.instantiateVariableFont(f, {"wght": (400, 700), "wdth": (92, 125)} if latin else {"wght": (400, 700), "wdth": 100})
            buf = io.BytesIO(); f.flavor = "woff2"; f.save(buf)
            data = base64.b64encode(buf.getvalue()).decode()
            ur = ",".join(f"U+{a:04X}" if a == b else f"U+{a:04X}-{b:04X}" for a, b in ranges)
            if not latin:
                ur += ",U+200C-200D,U+25CC"
            _face_cache[key] = (
                f'@font-face{{font-family:"Anek";src:url(data:font/woff2;base64,{data}) format("woff2");'
                f'font-weight:400 700;font-stretch:{"92% 125%" if latin else "100%"};font-display:swap;unicode-range:{ur};}}',
                len(buf.getvalue()))
        out.append(_face_cache[key])
    return out


def build_pages():
    base = (SRC / "base.css").read_text(encoding="utf-8")
    for page in sorted(SRC.glob("*.html")):
        html = page.read_text(encoding="utf-8")
        html = html.replace("{{REPO}}", REPO).replace("{{GH}}", GH).replace("{{SITE}}", SITE)
        faces = faces_for(set(html))
        html = html.replace("/*BASE*/", base).replace(
            "/*FONTS*/", "/* Anek by Ek Type, SIL Open Font License 1.1, subset for this page */\n" + "\n".join(f for f, _ in faces))
        (OUT / page.name).write_text(html, encoding="utf-8")
        print(f"{page.name:14s} {len(html) / 1024:5.0f} KB  (fonts {sum(n for _, n in faces) / 1024:.0f} KB)")


def build_images():
    (OUT / "favicon.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
        '<rect width="64" height="64" rx="12" fill="#F5C400"/>'
        '<rect x="7" y="7" width="50" height="50" rx="6" fill="none" stroke="#000" stroke-width="4"/>'
        '<path d="M22 18v28M22 33l14-15M27 28l11 18" fill="none" stroke="#000" stroke-width="6" stroke-linecap="square"/>'
        '</svg>\n', encoding="utf-8")
    try:
        from PIL import Image, ImageDraw, ImageFont, features
    except ImportError:
        print("Pillow missing: skipped og.png and apple-touch-icon.png"); return

    def anek(name, size, weight=700, width=100):
        f = ImageFont.truetype(str(font_file(name)), size, layout_engine=ImageFont.Layout.RAQM if features.check("raqm") else None)
        try: f.set_variation_by_axes([weight, width])
        except Exception: pass
        return f

    # apple touch icon
    im = Image.new("RGB", (180, 180), SIGNAL); d = ImageDraw.Draw(im)
    d.rounded_rectangle([14, 14, 165, 165], radius=14, outline=INK, width=8)
    d.text((90, 92), "K", font=anek("AnekLatin", 112, 700, 115), fill=INK, anchor="mm")
    im.save(OUT / "apple-touch-icon.png")

    # social share image, 1200 x 630: the board on white
    W, H = 1200, 630
    im = Image.new("RGB", (W, H), (255, 255, 255)); d = ImageDraw.Draw(im)
    bx0, by0, bx1, by1 = 60, 60, W - 60, 440
    d.rounded_rectangle([bx0, by0, bx1, by1], radius=12, fill=SIGNAL)
    d.rounded_rectangle([bx0 + 16, by0 + 16, bx1 - 16, by1 - 16], radius=6, outline=INK, width=6)
    if features.check("raqm"):
        y = 120
        for (name, word), x in zip([("AnekKannada", "ಕಾಫಿ"), ("AnekTelugu", "కాఫీ"), ("AnekTamil", "காபி")], (110, 470, 830)):
            d.text((x, y), word, font=anek(name, 110), fill=INK)
    d.text((110, 270), "KAAPI", font=anek("AnekLatin", 140, 700, 125), fill=INK)
    for x in (230, W - 242):
        for i, yy in enumerate(range(440, 560, 16)):
            d.rectangle([x, yy, x + 12, yy + 16], fill=INK if i % 2 == 0 else (255, 255, 255), outline=INK, width=2)
    d.rectangle([60, 556, W - 60, 561], fill=INK)
    d.text((60, 576), "Offline voice typing for Kannada, Telugu, Tamil and more", font=anek("AnekLatin", 30, 500), fill=(60, 64, 68))
    im.save(OUT / "og.png", optimize=True)
    print("images: favicon.svg, apple-touch-icon.png, og.png")


if __name__ == "__main__":
    build_pages()
    build_images()
