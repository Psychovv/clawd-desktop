"""GIF do Chefão em Dupla: os melhores pedaços de uma ou mais lutas de `boss_preview` em `src/demo.rs`.

    CLAWD_BOSS=0 CLAWD_WAR_DIR=/tmp/cobra cargo test --release boss_preview -- --ignored
    python3 tools/war_gif.py /tmp/cobra         # desenha as letras que faltaram, e aí roda de novo
    python3 tools/boss_gif.py docs guerra-chefao /tmp/cobra:60-90,480-520 /tmp/trem:40-80

Cada pedaço é `quadro inicial-quadro final`; o teste diz em que quadro cada golpe começa. Com `/2` no fim
(`60-90/2`), pula um quadro sim, um não. Precisa do Pillow.
"""

import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
from war_gif import FRAME_MS, frames  # noqa: E402


def cut(spec):
    """Os quadros pedidos de uma luta, com quanto cada um dura."""
    dir, _, ranges = spec.partition(":")
    want = {}
    for r in ranges.split(","):
        span, _, step = r.partition("/")
        a, b = map(int, span.split("-"))
        step = int(step or 1)
        want.update({i: step for i in range(a, b + 1, step)})
    return [(img, want[i] * FRAME_MS) for i, img in enumerate(frames(Path(dir))) if i in want]


if __name__ == "__main__":
    out, name = Path(sys.argv[1]), sys.argv[2]
    pics, times = [], []
    for spec in sys.argv[3:]:
        shots = cut(spec)
        # uma paleta por luta: os quadros vizinhos ficam iguais (arquivo menor) e um mapa não mancha a cor do outro
        w, h = shots[0][0].size
        strip = Image.new("RGB", (w, h * 12))
        for n in range(12):
            strip.paste(shots[n * (len(shots) - 1) // 11][0], (0, n * h))
        palette = strip.quantize(96, dither=Image.Dither.NONE)
        pics += [img.quantize(palette=palette, dither=Image.Dither.NONE) for img, _ in shots]
        times += [ms for _, ms in shots]
    path = out / f"{name}.gif"
    pics[0].save(path, save_all=True, append_images=pics[1:], duration=times, loop=0, optimize=True)
    print(path, len(pics), "quadros", path.stat().st_size)
