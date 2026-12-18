#!/usr/bin/env python3
"""Generate every platform icon from assets/icon/icon-1024.png (rendered with Lglass:
`lboxes --scene icon --size 1024x1024 --frames 2 --shot assets/icon/icon-1024.png`).
Run from the repo root:  python3 tools/make_icons.py
"""
import os
from PIL import Image, ImageDraw

SRC = "assets/icon/icon-1024.png"
OUT = "assets/icon"
src = Image.open(SRC).convert("RGB")


def rounded(img, size, radius_frac=0.2237):
    """iOS-style rounded square with transparent corners (4x supersampled mask)."""
    img = img.resize((size, size), Image.LANCZOS).convert("RGBA")
    k = 4
    m = Image.new("L", (size * k, size * k), 0)
    ImageDraw.Draw(m).rounded_rectangle([0, 0, size * k - 1, size * k - 1], radius=int(size * k * radius_frac), fill=255)
    img.putalpha(m.resize((size, size), Image.LANCZOS))
    return img


def save(img, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    img.save(path, optimize=True)


# desktop / web / linux (rounded, transparent corners)
for n in (16, 32, 48, 64, 128, 180, 192, 256, 512, 1024):
    save(rounded(src, n), f"{OUT}/icon-{n}.png")
rounded(src, 256).save(f"{OUT}/icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])

# apple-touch-icon / iOS: full-bleed, no alpha (the OS applies its own mask)
save(src.resize((180, 180), Image.LANCZOS), f"{OUT}/apple-touch-icon.png")
for name, px in (("AppIcon60x60@2x", 120), ("AppIcon60x60@3x", 180), ("AppIcon76x76@2x", 152), ("AppIcon83.5x83.5@2x", 167), ("AppIcon1024", 1024)):
    save(src.resize((px, px), Image.LANCZOS), f"{OUT}/ios/{name}.png")

# miniquad window icon: raw RGBA (16/32/64)
for n in (16, 32, 64):
    open(f"{OUT}/rgba{n}.bin", "wb").write(rounded(src, n).tobytes())

# Android: legacy launcher icons (rounded) + adaptive foreground (full-bleed, grid sits inside the safe zone)
legacy = {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}
adaptive = {"mdpi": 108, "hdpi": 162, "xhdpi": 216, "xxhdpi": 324, "xxxhdpi": 432}
for d, px in legacy.items():
    save(rounded(src, px), f"android/res/mipmap-{d}/ic_launcher.png")
for d, px in adaptive.items():
    save(src.resize((px, px), Image.LANCZOS), f"android/res/mipmap-{d}/ic_launcher_foreground.png")
os.makedirs("android/res/mipmap-anydpi-v26", exist_ok=True)
open("android/res/mipmap-anydpi-v26/ic_launcher.xml", "w").write(
    '<?xml version="1.0" encoding="utf-8"?>\n'
    '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
    '    <background android:drawable="@android:color/black"/>\n'
    '    <foreground android:drawable="@mipmap/ic_launcher_foreground"/>\n'
    '</adaptive-icon>\n'
)
print("icons written")
