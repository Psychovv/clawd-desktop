"""Converte a folha gravada pelo `sheet_preview` (src/demo.rs) em PNG.

    CLAWD_SHEET=/tmp/folha.rgba cargo test sheet_preview -- --ignored
    python3 tools/sheet_png.py /tmp/folha.rgba docs/enfeites.png
"""

import struct
import sys

from PIL import Image

data = open(sys.argv[1], "rb").read()
w, h = struct.unpack("<II", data[:8])
img = Image.frombuffer("RGBA", (w, h), data[8:], "raw", "BGRA", 0, 1).convert("RGB")
img.save(sys.argv[2])
