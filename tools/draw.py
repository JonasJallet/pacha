#!/usr/bin/env python3
import json
import math
import os
import subprocess
import sys
import tempfile

USAGE = '''usage: draw.py COMMAND ARGUMENTS
  write                 write skins/polite/yarn.svg and icons.svg from this drawing
  film FOLDER [NAME ...]  the README animations (all of them by default), filmed by the program's own engine'''

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SKIN = os.path.join(ROOT, 'skins', 'polite')

INK = '@ink@'
WHITE = '#ffffff'
YARN_RED = '#d9534f'
YARN_STRAND = '#a8322e'
YARN_LIGHT = '#ee8a84'
YARN_SHADE = '#bf4541'
YARN_RADIUS = 30
COAT = 'taupe'
SCENES = ('rest', 'call', 'joy', 'sleep', 'laser', 'yarn', 'carried', 'purr')
RATE = 30
QUALITY = 82


def dress(svg):
    with open(os.path.join(SKIN, 'coats.json'), encoding='utf-8') as source:
        palette = json.load(source)[COAT]
    svg = svg.replace(INK, palette['ink'])
    if '@' in svg:
        raise SystemExit(f'unknown colour role: {svg[svg.index("@"):svg.index("@") + 24]}')
    return svg


def yarn_pieces(r, angle, clip):
    line = r * 0.15

    def strand(offset, turn, bend, share):
        half = math.sqrt(max(r * r - offset * offset, 0)) * share
        points = [(-half, offset), (0, offset - r * bend), (half, offset)]
        cos, sin = math.cos(turn), math.sin(turn)
        (x0, y0), (x1, y1), (x2, y2) = [(x * cos - y * sin, x * sin + y * cos) for x, y in points]
        return f'M{x0:.2f},{y0:.2f} Q{x1:.2f},{y1:.2f} {x2:.2f},{y2:.2f}'

    def path(d, color, width):
        return f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{width:.2f}" stroke-linecap="round"/>'

    bands = []
    for turn, offsets in ((0.0, (-0.52, -0.12, 0.28)), (math.radians(100), (-0.32, 0.08, 0.48))):
        bands.append(path(' '.join(strand(k * r, angle + turn, 0.33, 0.95) for k in offsets), YARN_RED, r * 0.34))
        for k in offsets:
            bands.append(path(strand(k * r, angle + turn, 0.33, 0.95), YARN_STRAND, r * 0.22))
            bands.append(path(strand((k - 0.03) * r, angle + turn, 0.33, 0.78), YARN_LIGHT, r * 0.07))
    disc = f'<defs><clipPath id="{clip}"><circle r="{r:.2f}"/></clipPath></defs>'
    under = f'<circle r="{r * 1.19:.2f}" fill="{WHITE}"/><circle r="{r:.2f}" fill="{YARN_RED}"/>'
    strands = f'<g clip-path="url(#{clip})">{"".join(bands)}</g>'
    over = (f'<g clip-path="url(#{clip})"><circle cx="{-r * 0.3:.2f}" cy="{-r * 0.32:.2f}" r="{r * 1.08:.2f}" fill="none" '
            f'stroke="{YARN_SHADE}" stroke-width="{r * 0.42:.2f}" stroke-opacity="0.55"/></g>'
            f'<circle r="{r:.2f}" fill="none" stroke="{INK}" stroke-width="{line:.2f}"/>')
    return disc, under, strands, over


ICON_WHITE = '#ffffff'
LASER_RED = '#ff2d2d'
BASKET, BASKET_RIM, BASKET_CUSHION, BASKET_CAT = '#e7b57a', '#d4975a', '#f2a7a7', '#f8efe7'


def icon_pieces():
    def stroked(d, color=ICON_WHITE, width=1.7):
        return f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>'

    rays = ''.join(f'<line x1="{math.cos(a) * 9.5:.2f}" y1="{math.sin(a) * 9.5:.2f}" x2="{math.cos(a) * 11.2:.2f}" y2="{math.sin(a) * 11.2:.2f}" '
                   f'stroke="{LASER_RED}" stroke-width="1.4" stroke-linecap="round"/>' for a in (math.radians(d) for d in (-45, 45, 135, 225)))
    laser = (f'<circle r="7.5" fill="{LASER_RED}" fill-opacity="0.16"/><circle r="4.6" fill="{LASER_RED}" fill-opacity="0.35"/>'
             f'<circle r="2.8" fill="{LASER_RED}"/>{rays}')
    disc, _, strands, over = yarn_pieces(8.2, 0.6, 'icon-ball-disc')
    ball = f'{disc}<circle r="8.2" fill="{YARN_RED}"/>{strands}{over}'
    k = 0.86
    line = f'stroke="{INK}" stroke-width="{1.5 * k:.2f}" stroke-linejoin="round" stroke-linecap="round"'

    def at(x, y):
        return f'{x * k:.2f},{(y + 1.6) * k:.2f}'
    head = (f'<path d="M{at(-6.6, -7.4)} L{at(-6.3, -13.4)} L{at(-2.4, -10.2)} Z" fill="{BASKET_CAT}" {line}/>'
            f'<path d="M{at(6.6, -7.4)} L{at(6.3, -13.4)} L{at(2.4, -10.2)} Z" fill="{BASKET_CAT}" {line}/>'
            f'<path d="M{at(-7.8, -1)} C{at(-7.8, -12.6)} {at(7.8, -12.6)} {at(7.8, -1)} Z" fill="{BASKET_CAT}" {line}/>'
            f'<path d="M{at(-4.9, -6.0)} q{1.35 * k:.2f},{1.25 * k:.2f} {2.7 * k:.2f},0 M{at(2.2, -6.0)} q{1.35 * k:.2f},{1.25 * k:.2f} {2.7 * k:.2f},0" '
            f'fill="none" stroke="{INK}" stroke-width="{1.15 * k:.2f}" stroke-linecap="round"/>')
    weave = f'stroke="{INK}" stroke-width="{1.0 * k:.2f}" stroke-linecap="round"'
    body = (f'<path d="M{at(-10, -0.5)} L{at(10, -0.5)} L{at(7.6, 8.6)} Q{at(0, 10.6)} {at(-7.6, 8.6)} Z" fill="{BASKET}" {line}/>'
            f'<path d="M{at(-8.8, 3.4)} L{at(8.8, 3.4)} M{at(-8.1, 6.4)} L{at(8.1, 6.4)}" stroke-opacity="0.45" {weave}/>'
            f'<path d="M{at(-4.6, 0)} L{at(-3.9, 9.2)} M{at(0, 0)} L{at(0, 9.9)} M{at(4.6, 0)} L{at(3.9, 9.2)}" stroke-opacity="0.3" {weave}/>'
            f'<rect x="{-11.2 * k:.2f}" y="{(-3 + 1.6) * k:.2f}" width="{22.4 * k:.2f}" height="{3.4 * k:.2f}" rx="{1.6 * k:.2f}" fill="{BASKET_RIM}" {line}/>')
    corner = head + body
    seen = stroked('M-9,0.5 l3.6,3.6 l6.4,-7.2') + stroked('M-2,4.1 l0.1,0 l6.9,-7.8')
    teeth = ''.join(f'<line x1="{math.cos(a) * 6.3:.2f}" y1="{math.sin(a) * 6.3:.2f}" x2="{math.cos(a) * 8.6:.2f}" y2="{math.sin(a) * 8.6:.2f}" '
                    f'stroke="{ICON_WHITE}" stroke-width="2.6" stroke-linecap="round"/>' for a in (math.radians(d) for d in range(0, 360, 45)))
    settings = teeth + f'<circle r="5.6" fill="none" stroke="{ICON_WHITE}" stroke-width="1.7"/><circle r="2.2" fill="none" stroke="{ICON_WHITE}" stroke-width="1.7"/>'
    side = 7 * math.sin(math.radians(35))
    top = -7 * math.cos(math.radians(35))
    quit = stroked(f'M{side:.2f},{top:.2f} A7,7 0 1 1 {-side:.2f},{top:.2f}') + stroked('M0,-9 L0,-1.5')
    check = stroked('M-4.6,0.2 l3.2,3.2 l5.8,-6.4')
    back = stroked('M2.4,-5 L-2.6,0 L2.4,5', width=1.8)
    pencil = pencil_piece(stroked)
    return {'laser': laser, 'ball': ball, 'corner': corner, 'seen': seen, 'settings': settings, 'quit': quit, 'check': check,
            'back': back, 'pencil': pencil}


def pencil_piece(stroked):
    axis, side = (1 / math.sqrt(2), -1 / math.sqrt(2)), (1 / math.sqrt(2), 1 / math.sqrt(2))
    tip = (-4.4, 4.4)

    def point(along, across):
        return f'{tip[0] + along * axis[0] + across * side[0]:.2f},{tip[1] + along * axis[1] + across * side[1]:.2f}'
    body = f'M{point(0, 0)} L{point(3.0, 1.6)} L{point(11.8, 1.6)} L{point(11.8, -1.6)} L{point(3.0, -1.6)} Z'
    return stroked(body, width=1.5) + stroked(f'M{point(9.3, 1.6)} L{point(9.3, -1.6)}', width=1.5)


def icons_skin():
    groups = ''.join(f'<g id="icon-{name}" transform="translate(12,12)">{body}</g>' for name, body in icon_pieces().items())
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">{groups}</svg>'


def yarn_skin():
    centre = 40
    disc, under, strands, over = yarn_pieces(YARN_RADIUS, 0.0, 'yarn-disc')
    groups = ''.join(f'<g id="yarn-{name}" transform="translate({centre},{centre})">{body}</g>'
                     for name, body in (('under', under), ('strands', strands), ('over', over)))
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{2 * centre}" height="{2 * centre}" viewBox="0 0 {2 * centre} {2 * centre}">'
            f'<g transform="translate({centre},{centre})">{disc}</g>{groups}</svg>')


def film(folder, names):
    from PIL import Image
    for name in names:
        if name not in SCENES:
            raise SystemExit(f'unknown scene: {name}')
    os.makedirs(folder, exist_ok=True)
    engine = [os.path.join(HERE, 'cargo-capped.sh'), 'run', '--release', '--quiet', '-p', 'pacha-puppet', '--example', 'draw', '--']
    for name in names or SCENES:
        with tempfile.TemporaryDirectory(prefix='pacha-scene.') as work:
            subprocess.run([*engine, 'scene', name, work], check=True, stderr=subprocess.DEVNULL)
            frames = []
            for image in sorted(os.listdir(work)):
                with Image.open(os.path.join(work, image)) as source:
                    frames.append(source.convert('RGBA'))
        target = os.path.join(folder, f'{name}.webp')
        ends = [round(1000 * (index + 1) / RATE) for index in range(len(frames))]
        lasts = [end - start for start, end in zip([0, *ends], ends)]
        frames[0].save(target, save_all=True, append_images=frames[1:], duration=lasts, loop=0, quality=QUALITY, method=5)
        print(f'{target}: {len(frames)} frames, {len(frames) / RATE:.1f} s, {os.path.getsize(target) // 1024} KB')


def main():
    command = sys.argv[1] if len(sys.argv) > 1 else ''
    if command == 'write':
        for name, drawing in (('yarn', yarn_skin()), ('icons', icons_skin())):
            with open(os.path.join(SKIN, f'{name}.svg'), 'w', encoding='utf-8') as output:
                output.write(dress(drawing) + '\n')
        print(f'yarn.svg and icons.svg written to {SKIN}')
    elif command == 'film' and len(sys.argv) > 2:
        film(sys.argv[2], sys.argv[3:])
    else:
        raise SystemExit(USAGE)


if __name__ == '__main__':
    main()
