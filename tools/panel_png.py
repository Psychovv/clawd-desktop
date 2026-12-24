"""Prévia do painel de configurações a partir de `panel_preview` em `src/demo.rs`.

    CLAWD_PANEL_DIR=/tmp/painel cargo test --release panel_preview -- --ignored
    python3 tools/panel_png.py /tmp/painel         # desenha as letras que faltaram
    CLAWD_PANEL_DIR=/tmp/painel cargo test --release panel_preview -- --ignored
    python3 tools/panel_png.py /tmp/painel docs    # grava painel-*.png

Precisa do Pillow.
"""

import json
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
from duel_gif import glyphs  # noqa: E402


def build(dir, out):
    meta = json.loads((dir / "panel.json").read_text())
    w, h = meta["w"], meta["h"]
    size = w * h * 3
    data = (dir / "panel.bin").read_bytes()
    out.mkdir(parents=True, exist_ok=True)
    slug = {"Aparência": "aparencia", "Comportamento": "comportamento", "Lembretes": "lembretes",
            "Conexão": "online", "Duelo": "duelo", "Guerra": "guerra", "Sistema": "sistema", "Brincar": "diversao", "Equipe": "equipe",
            "Conquistas": "conquistas", "Teste": "teste-conexao", "Registro": "sistema-registro",
            "Regras": "guerra-regras", "Mapa do dia": "guerra-dia", "Chefão": "guerra-chefao", "Lutadores": "duelo-lutadores"}
    for i, name in enumerate(meta["tabs"]):
        img = Image.frombytes("RGB", (w, h), data[i * size:(i + 1) * size])
        path = out / f"painel-{slug.get(name, str(i))}.png"
        img.save(path, optimize=True)
        print(path, path.stat().st_size)


if __name__ == "__main__":
    d = Path(sys.argv[1])
    if len(sys.argv) > 2:
        build(d, Path(sys.argv[2]))
    else:
        print(glyphs(d), "textos")
