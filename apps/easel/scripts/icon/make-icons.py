#!/usr/bin/env python3
"""Generates every platform's app icons from easel.svg. Needs macOS 14+ (see render.swift).

Variants:
  full  background to the edge, for iOS (the system applies its own mask)
  tile  rounded tile with a transparent margin, for macOS, Windows, Linux and legacy Android
  art   the easel alone, for Android adaptive foregrounds
  wide  the easel alone on a wide transparent image, for Windows wide tiles and splash
"""
import json
import os
import re
import struct
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
RES = os.path.join(HERE, '..', '..', 'App_Resources')
SOURCE = open(os.path.join(HERE, 'easel.svg')).read()
DEFS = re.search(r'<defs>.*?</defs>', SOURCE, re.S).group(0)
BACKGROUND = re.search(r'<rect id="background"[^>]*/>', SOURCE).group(0)
ART = re.search(r'<g id="art">.*</g>', SOURCE, re.S).group(0)

work = tempfile.mkdtemp()
renderer = os.path.join(work, 'render')
subprocess.run(['swiftc', '-O', os.path.join(HERE, 'render.swift'), '-o', renderer], check=True)


def svg(width, height, body):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
            f'viewBox="0 0 {width} {height}">{DEFS}{body}</svg>')


def scaled_art(scale, cx, cy):
    # The art is drawn on a 1024 grid around (512, 512).
    return f'<g transform="translate({cx} {cy}) scale({scale}) translate(-512 -512)">{ART}</g>'


VARIANTS = {
    'full': lambda w, h: svg(1024, 1024, BACKGROUND + ART),
    # macOS icon grid: an 824 tile inside 1024, corner radius 185.
    'tile': lambda w, h: svg(1024, 1024, '<rect x="100" y="100" width="824" height="824" rx="185" fill="url(#bg)"/>'
                             + scaled_art(0.78, 512, 512)),
    # Android keeps the foreground inside a 66/108 circle.
    'art': lambda w, h: svg(w, h, scaled_art(0.56 * w / 1024, w / 2, h / 2)),
    'wide': lambda w, h: svg(w, h, scaled_art(0.78 * h / 1024, w / 2, h / 2)),
}


def render(variant, path, width, height=None):
    height = height or width
    src = os.path.join(work, f'{variant}-{width}x{height}.svg')
    if not os.path.exists(src):
        open(src, 'w').write(VARIANTS[variant](width, height))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    subprocess.run([renderer, src, path, str(width), str(height)], check=True)


def write_ico(path, sizes):
    images = []
    for size in sizes:
        png = os.path.join(work, f'ico-{size}.png')
        render('tile', png, size)
        images.append((size, open(png, 'rb').read()))
    out = struct.pack('<HHH', 0, 1, len(images))
    offset = 6 + 16 * len(images)
    for size, data in images:
        dim = 0 if size >= 256 else size
        out += struct.pack('<BBBBHHII', dim, dim, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    open(path, 'wb').write(out + b''.join(data for _, data in images))


# iOS and Mac Catalyst
appicon = os.path.join(RES, 'iOS', 'Assets.xcassets', 'AppIcon.appiconset')
contents = json.load(open(os.path.join(appicon, 'Contents.json')))
contents['images'] = [i for i in contents['images'] if i['idiom'] != 'mac']
for image in contents['images']:
    size = round(float(image['size'].split('x')[0]) * int(image['scale'][0]))
    render('full', os.path.join(appicon, image['filename']), size)
for points in (16, 32, 128, 256, 512):
    for scale in (1, 2):
        name = f'mac-{points}@{scale}x.png'
        render('tile', os.path.join(appicon, name), points * scale)
        contents['images'].append({'size': f'{points}x{points}', 'idiom': 'mac', 'filename': name, 'scale': f'{scale}x'})
json.dump(contents, open(os.path.join(appicon, 'Contents.json'), 'w'), indent=2)

# Android: legacy launcher icons plus an adaptive foreground over the background colour
android = os.path.join(RES, 'Android', 'src', 'main', 'res')
for density, scale in (('mdpi', 1), ('hdpi', 1.5), ('xhdpi', 2), ('xxhdpi', 3), ('xxxhdpi', 4)):
    render('tile', os.path.join(android, f'mipmap-{density}', 'ic_launcher.png'), round(48 * scale))
    render('art', os.path.join(android, f'mipmap-{density}', 'ic_launcher_foreground.png'), round(108 * scale))

# Windows
assets = os.path.join(RES, 'Windows', 'Assets')
for name in sorted(os.listdir(assets)):
    match = re.match(r'(Square44x44Logo|Square150x150Logo|StoreLogo|LockScreenLogo|icon|Wide310x150Logo|SplashScreen)\b', name)
    if not match or not name.endswith('.png'):
        continue
    path = os.path.join(assets, name)
    dims = subprocess.run(['sips', '-g', 'pixelWidth', '-g', 'pixelHeight', path], capture_output=True, text=True).stdout
    width, height = (int(v) for v in re.findall(r'pixel\w+: (\d+)', dims))
    render('tile' if width == height else 'wide', path, width, height)
write_ico(os.path.join(RES, 'Windows', 'app.ico'), (16, 24, 32, 48, 64, 128, 256))

# Linux
render('tile', os.path.join(RES, 'Linux', 'icon.png'), 512)
print('icons written')
