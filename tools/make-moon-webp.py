# T60.F: the moon of the installer window as WebP (<= 600 px, <= 150 KB) from docs/assets/aisana-moon-1024.png.
# The page shows it at 300 CSS px, so 600 px covers a 2x screen. The output is committed, so the build of
# installer/ui needs no Python: run this again only when the source picture changes.
#   python tools/make-moon-webp.py
import os
import sys

from PIL import Image

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
SRC = os.path.join(ROOT, "docs", "assets", "aisana-moon-1024.png")
DST = os.path.join(ROOT, "installer", "ui", "assets", "aisana-moon-600.webp")
SIDE = 600
LIMIT = 150 * 1024

img = Image.open(SRC).convert("RGBA")
img.thumbnail((SIDE, SIDE), Image.LANCZOS)
os.makedirs(os.path.dirname(DST), exist_ok=True)
for quality in range(90, 40, -5):
    img.save(DST, "WEBP", quality=quality, method=6, alpha_quality=100)  # lossless alpha: the soft halo bands otherwise
    size = os.path.getsize(DST)
    if size <= LIMIT:
        print(f"{DST}: {img.size[0]}x{img.size[1]}, quality {quality}, {size} bytes")
        sys.exit(0)
sys.exit(f"could not get the moon under {LIMIT} bytes")
