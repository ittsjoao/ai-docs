"""Gera icons/source.png (1024x1024) do Pops: folha de formulário contínuo sobre verde.
Uso: python icons/fonte-pops.py  (depois: cargo tauri icon icons/source.png)"""
from pathlib import Path
from PIL import Image, ImageDraw

T = 1024
S = 4  # supersampling para bordas suaves
VERDE, CLARO, PAPEL, AMBAR = "#23443a", "#e4f0e1", "#ffffff", "#d08a00"

img = Image.new("RGBA", (T * S, T * S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
d.rounded_rectangle((0, 0, T * S - 1, T * S - 1), radius=int(T * S * 0.18), fill=VERDE)

# folha branca (~70%) com faixas zebradas
fx0, fx1, fy0, fy1 = 160 * S, 864 * S, 112 * S, 912 * S
d.rectangle((fx0, fy0, fx1, fy1), fill=PAPEL)
# faixas claras entre as margens perfuradas, alternando com o branco
bx0, bx1 = fx0 + 112 * S, fx1 - 112 * S
altura = (fy1 - fy0) // 9
for i in (1, 3, 5, 7):
    y = fy0 + i * altura + altura // 2
    d.rectangle((bx0, y, bx1, y + altura), fill=CLARO)

# perfurações (trator) nas duas bordas
r = 17 * S
for cx in (fx0 + 56 * S, fx1 - 56 * S):
    for k in range(8):
        cy = fy0 + (k * 2 + 1) * (fy1 - fy0) // 16
        d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=VERDE)

# ponto âmbar pequeno, perto do canto superior direito da folha
a = 44 * S
cx, cy = bx1 - 4 * S, fy0 + 52 * S
d.ellipse((cx - a, cy - a, cx + a, cy + a), fill=AMBAR)

out = img.resize((T, T), Image.LANCZOS)
out.save(Path(__file__).with_name("source.png"), optimize=False)
