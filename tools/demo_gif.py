"""Monta os GIFs do README a partir das cenas gravadas por `src/demo.rs`.

    CLAWD_DEMO_DIR=/tmp/demo cargo test --release demo_scenes -- --ignored
    python3 tools/demo_gif.py /tmp/demo docs

Desenha o "desktop" (monitores, janelas e barra de tarefas), cola os Clawds e escreve os balões
de fala e os nomes. Precisa do Pillow.
"""

import json
import struct
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

BG = (24, 22, 34)
WALL = (46, 52, 78)
WALL2 = (58, 66, 98)
BAR = (30, 32, 46)
WIN = (236, 236, 242)
WIN_TITLE = (90, 110, 170)
BUBBLE = (251, 250, 255)
BORDER = (42, 37, 64)
INK = (27, 20, 17)
TAG = (42, 37, 64)
TASKBAR = 22
PAD = 14


def font(size, bold=False):
    names = ["DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"]
    for n in names:
        for d in ["/usr/share/fonts/truetype/dejavu/", ""]:
            try:
                return ImageFont.truetype(d + n, size)
            except OSError:
                pass
    return ImageFont.load_default()


FONT = font(13)
TAG_FONT = font(11, bold=True)


def background(meta):
    mons = meta["monitors"]
    right = max(m[2] for m in mons)
    bottom = max(m[3] for m in mons)
    img = Image.new("RGB", (int(right) + 2 * PAD, int(bottom) + TASKBAR + 2 * PAD), BG)
    d = ImageDraw.Draw(img)
    for left, top, r, b in mons:
        x0, y0, x1, y1 = left + PAD, top + PAD, r + PAD, b + PAD
        # papel de parede: degradê simples
        for y in range(int(y0), int(y1)):
            k = (y - y0) / max(1, y1 - y0)
            c = tuple(int(WALL[i] + (WALL2[i] - WALL[i]) * k) for i in range(3))
            d.line([(x0, y), (x1 - 1, y)], fill=c)
        d.rectangle([x0, y1, x1 - 1, y1 + TASKBAR - 1], fill=BAR)
        d.rounded_rectangle([x0 + 8, y1 + 5, x0 + 22, y1 + TASKBAR - 6], 3, fill=(120, 140, 220))
        for i in range(3):
            d.rounded_rectangle([x0 + 32 + i * 22, y1 + 6, x0 + 46 + i * 22, y1 + TASKBAR - 7], 3, fill=(80, 86, 110))
    for left, top, r, b in meta["windows"]:
        x0, y0, x1, y1 = left + PAD, top + PAD, r + PAD, b + PAD
        d.rectangle([x0 + 3, y0 + 4, x1 + 3, y1 + 4], fill=(20, 20, 30))
        d.rectangle([x0, y0, x1 - 1, y1 - 1], fill=WIN)
        d.rectangle([x0, y0, x1 - 1, y0 + 14], fill=WIN_TITLE)
        for i, c in enumerate([(232, 96, 92), (240, 190, 80), (110, 200, 110)]):
            d.ellipse([x1 - 14 - i * 11, y0 + 4, x1 - 7 - i * 11, y0 + 11], fill=c)
        for i in range(5):
            w = (x1 - x0 - 30) * (0.5 + 0.45 * ((i * 37) % 10) / 10)
            yy = y0 + 26 + i * 16
            if yy + 6 < y1:
                d.rounded_rectangle([x0 + 12, yy, x0 + 12 + w, yy + 6], 3, fill=(200, 202, 214))
    return img


EMOJI = {}


def is_emoji(ch):
    return ord(ch) >= 0x1F000 or 0x2600 <= ord(ch) < 0x2800


def emoji(ch):
    """Carinha colorida do tamanho da letra (vazia se a máquina não tem a fonte)."""
    if ch not in EMOJI:
        img = Image.new("RGBA", (136, 128), (0, 0, 0, 0))
        try:
            big = ImageFont.truetype("/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf", 109)
            ImageDraw.Draw(img).text((0, 0), ch, font=big, embedded_color=True)
        except OSError:
            pass
        EMOJI[ch] = img.resize((15, 14), Image.Resampling.LANCZOS)
    return EMOJI[ch]


def width_of(text):
    return sum(16 if is_emoji(c) else FONT.getlength(c) for c in text if c != "\ufe0f")


def write(img, x, y, text):
    """Uma linha do balão, com as carinhas no meio."""
    d = ImageDraw.Draw(img)
    run = ""
    for c in text.replace("\ufe0f", "") + "\0":
        if c != "\0" and not is_emoji(c):
            run += c
            continue
        d.text((x, y), run, font=FONT, fill=INK)
        x, run = x + FONT.getlength(run), ""
        if c != "\0":
            img.paste(emoji(c), (int(x), int(y) + 1), emoji(c))
            x += 16


def wrap(text, width):
    words, lines, cur = text.split(), [], ""
    for w in words:
        t = (cur + " " + w).strip()
        if width_of(t) > width and cur:
            lines.append(cur)
            cur = w
        else:
            cur = t
    lines.append(cur)
    return lines


def bubble(img, cx, head, text, limit, taken):
    d = ImageDraw.Draw(img)
    lines = wrap(text, 150)
    lh = 16
    tw = max(width_of(l) for l in lines)
    w, h = tw + 14, lh * len(lines) + 8
    x0 = min(max(cx - w / 2, limit[0] + 2), limit[1] - w - 2)
    y1 = head - 8
    # o outro já falou ali: este sobe (o bico fica mais comprido)
    for bx0, by0, bx1, by1 in taken:
        if x0 < bx1 + 3 and x0 + w > bx0 - 3 and y1 - h < by1 + 3 and y1 > by0 - 3:
            y1 = by0 - 4
    # nunca sai pelo topo da imagem: desce para o lado da cabeça
    y1 = max(y1, h + 3)
    y0 = y1 - h
    taken.append((x0, y0, x0 + w, y1))
    tip = min(head - 2, y1 + 6)
    d.line([(cx, y1), (cx, tip)], fill=BORDER, width=2)
    d.polygon([(cx - 5, y1 - 1), (cx + 5, y1 - 1), (cx, y1 + 6)], fill=BUBBLE, outline=BORDER)
    d.rounded_rectangle([x0, y0, x0 + w, y1], 6, fill=BUBBLE, outline=BORDER, width=2)
    d.rectangle([cx - 4, y1 - 2, cx + 4, y1], fill=BUBBLE)
    for i, l in enumerate(lines):
        write(img, x0 + 7, y0 + 4 + i * lh, l)


def tag(d, cx, head, text):
    w = TAG_FONT.getlength(text) + 10
    d.rounded_rectangle([cx - w / 2, head - 19, cx + w / 2, head - 5], 5, fill=TAG)
    d.text((cx - w / 2 + 5, head - 18), text, font=TAG_FONT, fill=(255, 255, 255))


def covered(f, cx, head):
    """Outro Clawd logo acima da cabeça (de carona, pulando por cima): sem plaquinha."""
    for left, top, w, h, _ in f["s"]:
        mid = left + w / 2
        feet = top + h
        if abs(mid - cx) < 30 and head - 40 < feet < head + 14:
            return True
    return False


def sprite(bin_data, off, w, h):
    px = struct.unpack_from(f"<{w * h}I", bin_data, off)
    rgba = bytearray(w * h * 4)
    for i, p in enumerate(px):
        a = p >> 24
        if a == 0:
            continue
        r, g, b = (p >> 16) & 255, (p >> 8) & 255, p & 255
        # pré-multiplicado → direto
        if a < 255:
            r, g, b = (min(255, c * 255 // a) for c in (r, g, b))
        rgba[i * 4: i * 4 + 4] = bytes((r, g, b, a))
    return Image.frombytes("RGBA", (w, h), bytes(rgba))


def build(scene, out, speed=1.0, step=1):
    meta = json.loads((scene / "meta.json").read_text())
    bin_data = (scene / "sprites.bin").read_bytes()
    frames = [json.loads(l) for l in (scene / "frames.jsonl").read_text().splitlines()]
    base = background(meta)
    if scene.name == "online":
        d = ImageDraw.Draw(base)
        for i, (left, top, _, _) in enumerate(meta["monitors"]):
            d.text((left + PAD + 10, top + PAD + 8), f"PC {i + 1}", font=font(16, bold=True), fill=(255, 255, 255))
    cache = {}
    imgs = []
    for f in frames[::step]:
        img = base.copy()
        for left, top, w, h, off in f["s"]:
            if off not in cache:
                cache[off] = sprite(bin_data, off, w, h)
            img.paste(cache[off], (left + PAD, top + PAD), cache[off])
        d = ImageDraw.Draw(img)
        taken = []
        # balões primeiro (de baixo para cima), depois os nomes onde não tem nada em cima
        for cx, head, kind, text in sorted(f["t"], key=lambda t: (t[2] != "b", -t[1])):
            mon = next((m for m in meta["monitors"] if m[0] <= cx < m[2]), meta["monitors"][0])
            if kind == "b":
                bubble(img, cx + PAD, head + PAD, text, (mon[0] + PAD, mon[2] + PAD), taken)
            elif not covered(f, cx, head):
                tag(d, cx + PAD, head + PAD, text)
        imgs.append(img.quantize(colors=96, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE))
    ms = int(meta["frame_ms"] * step / speed)
    imgs[0].save(out, save_all=True, append_images=imgs[1:], duration=ms, loop=0, optimize=True, disposal=1)
    print(out, len(imgs), "quadros", out.stat().st_size // 1024, "KB")


if __name__ == "__main__":
    src, dst = Path(sys.argv[1]), Path(sys.argv[2])
    dst.mkdir(parents=True, exist_ok=True)
    plan = {"batalha": (1.5, 1), "pega-pega": (1.5, 1), "brincadeiras": (1.0, 1), "fisica": (1.0, 1), "gatinho": (1.5, 1), "invasao": (1.4, 1), "online": (1.0, 1)}
    for name, (speed, step) in plan.items():
        if (src / name / "meta.json").exists():
            build(src / name, dst / f"{name}.gif", speed, step)
