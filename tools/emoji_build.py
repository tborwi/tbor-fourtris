#!/usr/bin/env python3
"""Build assets/emoji.bin (2026-12-23): every fully-qualified emoji from Unicode's emoji-test.txt, drawn with
Noto Color Emoji (OFL) and turned into a 32x32 SNES-style sprite: cropped to the glyph, fit in 32x32, area-averaged,
alpha cut at 50 %, 15 colours, 15-bit colour (the same look as the photo faces and the in-game picture engine).

Usage: python3 tools/emoji_build.py FONT.ttf tools/emoji/emoji-test.txt assets/emoji.bin
Format (little endian): b"FEMO", u16 count, u8 groups, groups as (u8 len, ascii name); per emoji: u8 group,
u8 name len, name (A-Z 0-9 space -), u8 seq len, seq (UTF-8), 1024 x u16 (bit 15 = opaque, RGB555).
Emoji the font cannot draw as one glyph (newer than the font) are skipped.
"""
import re, struct, sys, unicodedata
from PIL import Image, ImageDraw, ImageFont

font_path, test_path, out_path = sys.argv[1:4]
font = ImageFont.truetype(font_path, 109)

def clean(name):
    s = unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode().upper()
    s = s.replace("FLAG:", "FLAG").replace(":", "").replace(",", "").replace(".", "").replace("&", "AND")
    s = re.sub(r"[^A-Z0-9 \-']", " ", s)
    return re.sub(r" +", " ", s).strip()

def render(seq):
    im = Image.new("RGBA", (400, 160), (0, 0, 0, 0))
    ImageDraw.Draw(im).text((10, 10), seq, font=font, embedded_color=True)
    bb = im.getbbox()
    if not bb or bb[2] - bb[0] > 150:  # nothing, or fell apart into several glyphs
        return None
    return im.crop(bb)

def sprite(im, n=32):
    w, h = im.size
    k = n / max(w, h)
    nw, nh = max(1, round(w * k)), max(1, round(h * k))
    small = im.resize((nw, nh), Image.BOX)  # PIL BOX on RGBA premultiplies
    can = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    can.paste(small, ((n - nw) // 2, (n - nh) // 2))
    px = list(can.getdata())
    opaque = [a >= 128 for (_, _, _, a) in px]
    rgb = Image.new("RGB", (n, n))
    rgb.putdata([(r, g, b) for (r, g, b, _) in px])
    q = rgb.quantize(15, method=Image.Quantize.MEDIANCUT).convert("RGB")
    out = []
    for o, (r, g, b) in zip(opaque, q.getdata()):
        out.append(0x8000 | (r >> 3) << 10 | (g >> 3) << 5 | (b >> 3) if o else 0)
    return out

groups, entries, group = [], [], ""
for line in open(test_path, encoding="utf-8"):
    if line.startswith("# group:"):
        group = clean(line.split(":", 1)[1])
        groups.append(group)
        continue
    m = re.match(r"^([0-9A-F ]+);\s*fully-qualified\s*#\s*(\S+)\s+E[\d.]+\s+(.*)$", line)
    if not m:
        continue
    seq = "".join(chr(int(c, 16)) for c in m.group(1).split())
    im = render(seq)
    if im is None:
        continue
    entries.append((groups.index(group), clean(m.group(3)), seq, sprite(im)))

seen = set()
with open(out_path, "wb") as f:
    f.write(b"FEMO" + struct.pack("<HB", len(entries), len(groups)))
    for g in groups:
        b = g.encode()[:255]
        f.write(struct.pack("<B", len(b)) + b)
    for gi, name, seq, pix in entries:
        base, k = name, 2
        while name in seen:
            name = f"{base} {k}"; k += 1
        seen.add(name)
        nb, sb = name.encode()[:255], seq.encode()
        f.write(struct.pack("<BB", gi, len(nb)) + nb + struct.pack("<B", len(sb)) + sb)
        f.write(struct.pack("<1024H", *pix))
print(len(entries), "emoji,", len(groups), "groups ->", out_path)
