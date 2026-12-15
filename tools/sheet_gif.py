"""Folha animada com todas as animações de um bichinho (para o README).

    CLAWD_SHEET_DIR=/tmp/folha CLAWD_PREVIEW_KIND=gato cargo test anim_sheet -- --ignored
    python3 tools/sheet_gif.py /tmp/folha docs/gatinho-animacoes.gif

Precisa do Pillow.
"""

import json
import struct
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

BG = (30, 28, 42)
CELL_BG = (40, 38, 56)
TEXT = (226, 222, 240)
COLS = 7
LABEL = 18
GAP = 4


def font(size):
    for d in ["/usr/share/fonts/truetype/dejavu/", ""]:
        try:
            return ImageFont.truetype(d + "DejaVuSans.ttf", size)
        except OSError:
            pass
    return ImageFont.load_default()


def main():
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    meta = json.loads((src / "sheet.json").read_text())
    data = (src / "sheet.bin").read_bytes()
    w, h, n, names = meta["w"], meta["h"], meta["frames"], meta["names"]
    rows = (len(names) + COLS - 1) // COLS
    cell_w, cell_h = w, h + LABEL
    size = (COLS * (cell_w + GAP) + GAP, rows * (cell_h + GAP) + GAP)
    f = font(12)

    base = Image.new("RGB", size, BG)
    d = ImageDraw.Draw(base)
    for i, name in enumerate(names):
        x, y = GAP + (i % COLS) * (cell_w + GAP), GAP + (i // COLS) * (cell_h + GAP)
        d.rounded_rectangle([x, y, x + cell_w - 1, y + cell_h - 1], 6, fill=CELL_BG)
        tw = f.getlength(name)
        d.text((x + (cell_w - tw) / 2, y + h + 1), name, font=f, fill=TEXT)

    frame_px = w * h
    imgs = []
    for k in range(n):
        img = base.copy()
        for i in range(len(names)):
            off = ((i * n) + k) * frame_px * 4
            px = struct.unpack_from(f"<{frame_px}I", data, off)
            rgba = bytearray(frame_px * 4)
            for j, p in enumerate(px):
                a = p >> 24
                if a == 0:
                    continue
                r, g, b = (p >> 16) & 255, (p >> 8) & 255, p & 255
                if a < 255:
                    r, g, b = (min(255, c * 255 // a) for c in (r, g, b))
                rgba[j * 4: j * 4 + 4] = bytes((r, g, b, a))
            sprite = Image.frombytes("RGBA", (w, h), bytes(rgba))
            x, y = GAP + (i % COLS) * (cell_w + GAP), GAP + (i // COLS) * (cell_h + GAP)
            img.paste(sprite, (x, y), sprite)
        imgs.append(img.quantize(colors=128, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE))
    imgs[0].save(out, save_all=True, append_images=imgs[1:], duration=meta["frame_ms"], loop=0, optimize=True, disposal=1)
    print(out, len(imgs), "quadros", out.stat().st_size // 1024, "KB")


if __name__ == "__main__":
    main()
