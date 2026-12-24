"""Prévia do duelo (jogo de luta) a partir de `duel_preview` em `src/demo.rs`.

    CLAWD_DUEL_DIR=/tmp/duelo cargo test --release duel_preview -- --ignored
    python3 tools/duel_gif.py /tmp/duelo        # desenha as letras que faltaram
    CLAWD_DUEL_DIR=/tmp/duelo cargo test --release duel_preview -- --ignored
    python3 tools/duel_gif.py /tmp/duelo docs   # monta duelo.gif e duelo-momentos.png

O mesmo com `CLAWD_FIGHTERS_DIR` e `fighters_preview` monta duelo-lutadores.png.

Precisa do Pillow.
"""

import json
import struct
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def font(px, bold=True):
    name = "DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"
    for d in ["/usr/share/fonts/truetype/dejavu/", ""]:
        try:
            return ImageFont.truetype(d + name, px)
        except OSError:
            pass
    return ImageFont.load_default()


def glyphs(dir):
    """Letras que o Rust pediu (texto, altura) -> máscaras 8 bits, somadas às que já tinha."""
    meta_path, bin_path = dir / "glyphs.json", dir / "glyphs.bin"
    meta = json.loads(meta_path.read_text()) if meta_path.exists() else []
    data = bytearray(bin_path.read_bytes()) if bin_path.exists() else bytearray()
    have = {(m[0], m[1]) for m in meta}
    for text, px in json.loads((dir / "wanted.json").read_text()):
        if (text, px) in have:
            continue
        # altura + 1000: letra normal (sem negrito)
        real = px % 1000
        f = font(max(8, int(real * 0.8)), bold=px < 1000)
        x0, y0, x1, y1 = f.getbbox(text)
        w, h = max(1, x1), max(1, real)
        img = Image.new("L", (w, h), 0)
        ImageDraw.Draw(img).text((0, (h - (y1 + y0)) // 2), text, font=f, fill=255)
        meta.append([text, px, w, h, len(data)])
        data += img.tobytes()
        have.add((text, px))
    meta_path.write_text(json.dumps(meta, ensure_ascii=False))
    bin_path.write_bytes(bytes(data))
    return len(meta)


def build(dir, out):
    meta = json.loads((dir / "duel.json").read_text())
    w, h = meta["w"], meta["h"]
    size = w * h * 3
    out.mkdir(parents=True, exist_ok=True)
    moments = (dir / "moments.bin").read_bytes()
    shots = [Image.frombytes("RGB", (w, h), moments[i * size:(i + 1) * size]) for i in range(len(meta["moments"]))]
    cols = meta.get("cols", 2)
    # os cinco lutadores, numa faixa em cima
    cast = None
    if meta.get("cast"):
        data = (dir / "cast.bin").read_bytes()
        cast = Image.frombytes("RGB", (w * 2, len(data) // (w * 6)), data)
        d = ImageDraw.Draw(cast)
        for i, name in enumerate(["Clawd", "Gatinho", "Pirata", "Viking", "Astronauta"]):
            f = font(20)
            d.text((w * 2 * (i + 0.5) / 5 - f.getlength(name) / 2, 8), name, font=f, fill=(230, 226, 245))
    top = cast.height if cast else 0
    rows = (len(shots) + cols - 1) // cols
    label = 26
    sheet = Image.new("RGB", (w * cols, (h + label) * rows + top), (14, 12, 20))
    d = ImageDraw.Draw(sheet)
    if cast:
        sheet.paste(cast, (0, 0))
    for i, (img, name) in enumerate(zip(shots, meta["moments"])):
        x, y = (i % cols) * w, top + (i // cols) * (h + label)
        sheet.paste(img, (x, y + label))
        d.text((x + 10, y + 4), name, font=font(16), fill=(230, 226, 245))
    sheet.save(out / f"{meta['name']}.png")
    frames = (dir / "gif.bin").read_bytes()
    imgs = [Image.frombytes("RGB", (w, h), frames[i * size:(i + 1) * size]).resize((w * 2 // 3, h * 2 // 3), Image.LANCZOS) for i in range(meta["gif"])]
    if imgs:
        # uma paleta só para todos os quadros (senão a cor do fundo fica pulando)
        some = imgs[:: max(1, len(imgs) // 12)]
        strip = Image.new("RGB", (imgs[0].width, imgs[0].height * len(some)))
        for i, im in enumerate(some):
            strip.paste(im, (0, i * im.height))
        shared = strip.quantize(colors=200, method=Image.Quantize.MEDIANCUT)
        pal = [im.quantize(palette=shared, dither=Image.Dither.NONE) for im in imgs]
        pal[0].save(out / "duelo.gif", save_all=True, append_images=pal[1:], duration=meta["gif_ms"], loop=0, optimize=True)
    print(f"{len(shots)} momentos, {len(imgs)} quadros no GIF")


if __name__ == "__main__":
    dir = Path(sys.argv[1])
    if len(sys.argv) > 2:
        build(dir, Path(sys.argv[2]))
    else:
        print(f"{glyphs(dir)} textos")
