"""GIF da Guerra de Clawds a partir de `war_preview` em `src/demo.rs`.

    CLAWD_WAR_DIR=/tmp/guerra cargo test --release war_preview -- --ignored
    python3 tools/war_gif.py /tmp/guerra         # desenha as letras que faltaram
    CLAWD_WAR_DIR=/tmp/guerra cargo test --release war_preview -- --ignored
    python3 tools/war_gif.py /tmp/guerra docs    # grava guerra.gif

Precisa do Pillow.
"""

import json
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
from duel_gif import glyphs  # noqa: E402

FRAME_MS = 80


def frames(dir):
    meta = json.loads((dir / "war.json").read_text())
    w, h = meta["w"], meta["h"]
    size = w * h * 3
    with open(dir / "war.bin", "rb") as f:
        for _ in range(meta["frames"]):
            yield Image.frombytes("RGB", (w, h), f.read(size))


def build(dir, out, name):
    ms = json.loads((dir / "war.json").read_text()).get("ms", FRAME_MS)
    out.mkdir(parents=True, exist_ok=True)
    shots = [f.quantize(64, dither=Image.Dither.NONE) for f in frames(dir)]
    path = out / f"{name}.gif"
    shots[0].save(path, save_all=True, append_images=shots[1:], duration=ms, loop=0, optimize=True)
    print(path, len(shots), "quadros", path.stat().st_size)


def sheet(dir, out, name):
    """As cenas de `war_moments` (ou de `war_arsenal`) lado a lado."""
    shots, gap = list(frames(dir)), 8
    (w, h), rows = shots[0].size, (len(shots) + 1) // 2
    page = Image.new("RGB", (w * 2 + gap, h * rows + gap * (rows - 1)), (14, 12, 20))
    for i, shot in enumerate(shots):
        page.paste(shot, (i % 2 * (w + gap), i // 2 * (h + gap)))
    path = out / f"guerra-{name}.png"
    page.quantize(128, dither=Image.Dither.NONE).save(path, optimize=True)
    print(path, path.stat().st_size)


if __name__ == "__main__":
    d = Path(sys.argv[1])
    if sys.argv[3:] in (["novidades"], ["worms"]):
        sheet(d, Path(sys.argv[2]), sys.argv[3])
    elif len(sys.argv) > 2:
        build(d, Path(sys.argv[2]), sys.argv[3] if len(sys.argv) > 3 else "guerra")
    else:
        print(glyphs(d), "textos")
