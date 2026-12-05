"""Gera icons/source.png (1024x1024) do Pops: listagem zebrada verde com ponto âmbar.
Uso: python icons/fonte-pops.py  (depois: cargo tauri icon icons/source.png)"""
from pathlib import Path
from PIL import Image, ImageDraw

T = 1024
S = 4  # supersampling para bordas suaves
VERDE, CLARO, AMBAR = "#23443a", "#e4f0e1", "#d08a00"

img = Image.new("RGBA", (T * S, T * S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
d.rounded_rectangle((0, 0, T * S - 1, T * S - 1), radius=int(T * S * 0.18), fill=VERDE)

# três faixas claras alternadas com o verde, ocupando o centro
x0, x1 = 176 * S, 848 * S
alt, gap = 128 * S, 56 * S
topo = (T * S - (3 * alt + 2 * gap)) // 2
for i in range(3):
    y = topo + i * (alt + gap)
    d.rounded_rectangle((x0, y, x1, y + alt), radius=24 * S, fill=CLARO)

# ponto âmbar no canto superior direito das faixas
r = 64 * S
cx, cy = x1, topo
d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=AMBAR, outline=VERDE, width=24 * S)

out = img.resize((T, T), Image.LANCZOS)
out.save(Path(__file__).with_name("source.png"), optimize=False)
