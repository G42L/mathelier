#!/usr/bin/env python3
"""Puts the app's own screens into the pictures for Google Play.

    pip install playwright && scripts/store_pictures.py

Takes the screens from android/app/build/screenshots, which the screen tests
draw, or from the folder given as argument."""
import base64
import sys
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent.parent
SCREENS = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "android/app/build/screenshots"
STORE = ROOT / "docs/store"
PICTURES = [
    ("results", "results", "Exact answers, shown like in a textbook"),
    ("steps", "steps-quadratic", "Equations and calculus, step by step"),
    ("graphs", "graphs", "Graphs you can touch, trace and slide"),
    ("surfaces", "surfaces", "Surfaces in 3D"),
    ("geometry", "geometry", "Geometry that moves with your finger"),
    ("slopes", "slopes", "Differential equations and their solutions"),
    ("statistics", "statistics", "Tables, statistics and tests"),
    ("python", "python", "Python scripts, built in"),
]
PAGE = """<style>*{{margin:0;box-sizing:border-box}}</style>
<div style="width:1080px;height:1920px;background:#F2B22E;font-family:Roboto,sans-serif;display:flex;flex-direction:column;align-items:center">
<div style="height:250px;width:960px;display:flex;align-items:center;justify-content:center;text-align:center;color:#16304A;font-size:62px;font-weight:700;line-height:1.15;text-wrap:balance">{title}</div>
<img src="data:image/png;base64,{image}" style="height:1610px;border-radius:28px;box-shadow:0 10px 40px #16304A40"></div>"""

for old in STORE.glob("phone-*.png"):
    old.unlink()
with sync_playwright() as p:
    browser = p.chromium.launch(channel="chrome", args=["--no-sandbox"])
    page = browser.new_page(viewport={"width": 1080, "height": 1920})
    for number, (name, screen, title) in enumerate(PICTURES, 1):
        image = base64.b64encode((SCREENS / f"{screen}.png").read_bytes()).decode()
        page.set_content(PAGE.format(title=title, image=image))
        page.wait_for_timeout(200)
        page.screenshot(path=STORE / f"phone-{number}-{name}.png")
    browser.close()
