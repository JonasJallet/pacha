#!/usr/bin/env python3
import json
import math
import os
import subprocess
import sys

USAGE = '''usage: draw.py COMMAND ARGUMENTS
  write                            write skins/polite from this drawing: patterns/*.svg, cat.svg, rig.json, yarn.svg, icons.svg
  sheet TARGET.png [POSE ...]      the poses side by side (all of them by default)
  film ANIMATION TARGET.png [--images N] [--pose POSE] [--gif]
                                   an animation frame by frame, --gif also writes TARGET.gif
  demo TARGET.gif                  a short story: it calls, cheers, walks and sleeps
  gifs FOLDER [NAME ...]           the README animations (all of them by default)
  coats TARGET.png [--bare]        every coat with every pattern, plus TARGET-poses.png
  icon FOLDER                      the application icon: pacha.svg and PNGs at 48, 128 and 256
  reference TARGET.json            the reference timeline the program's tests compare against'''

HERE =os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SKIN = os.path.join(ROOT, 'skins', 'polite')
CANVAS = (400, 400)
GROUND = 372

INK = '@ink@'
FUR = '@light@'
SHADE = '@lightShade@'
PATCH = '@main@'
MAIN_SHADE = '@mainShade@'
GREY = '@mainSoft@'
STRIPE = '@stripe@'
SECOND = '@second@'
EYE = '@eye@'
MUZZLE = '@muzzle@'
EAR_IN = '#f2b4bb'
NOSE = '#ee8e9e'
NOSE_INK = '#c96a7c'
MOUTH_IN = '#5c2a36'
TONGUE = '#f08a9c'
WHITE = '#ffffff'
YARN_RED = '#d9534f'
YARN_STRAND = '#a8322e'
YARN_LIGHT = '#ee8a84'
YARN_SHADE = '#bf4541'
YARN_RADIUS = 30

ROLES = ('ink', 'light', 'lightShade', 'main', 'mainShade', 'mainSoft', 'stripe', 'second', 'muzzle', 'eye')
PATTERNS = ('spots', 'plain', 'tabby', 'siamese', 'tuxedo', 'calico')
COAT = 'taupe'


def coats():
    with open(os.path.join(SKIN, 'coats.json'), encoding='utf-8') as source:
        return json.load(source)


def dress(svg, coat=None):
    palette = coats()[coat or COAT]
    for role in ROLES:
        svg = svg.replace(f'@{role}@', palette[role])
    if '@' in svg:
        raise SystemExit(f'unknown colour role: {svg[svg.index("@"):svg.index("@") + 24]}')
    return svg

FACE = -12
IW = 5
HALO = 7
ROUND = 'stroke-linecap="round" stroke-linejoin="round"'


def blob(d, fill):
    return (f'<path d="{d}" fill="{WHITE}" stroke="{WHITE}" stroke-width="{2 * (IW + HALO)}" stroke-linejoin="round"/>',
            f'<path d="{d}" fill="{INK}" stroke="{INK}" stroke-width="{2 * IW}" stroke-linejoin="round"/>',
            f'<path d="{d}" fill="{fill}"/>')


def limb(d, width, fill):
    return (f'<path d="{d}" fill="none" {ROUND} stroke="{WHITE}" stroke-width="{width + 2 * (IW + HALO)}"/>',
            f'<path d="{d}" fill="none" {ROUND} stroke="{INK}" stroke-width="{width + 2 * IW}"/>',
            f'<path d="{d}" fill="none" {ROUND} stroke="{fill}" stroke-width="{width}"/>')


def oval(cx, cy, rx, ry):
    return f'M {cx - rx} {cy} a {rx} {ry} 0 1 0 {2 * rx} 0 a {rx} {ry} 0 1 0 {-2 * rx} 0 Z'


def stroke(d, width=4.5, color=INK, extra=''):
    return f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{width}" {ROUND}{extra}/>'


def clipped(name, d, base, marks):
    return (f'<mask id="mask-{name}" maskUnits="userSpaceOnUse" x="-50" y="-50" width="500" height="500">'
            f'<path d="{d}" fill="{WHITE}"/></mask><g mask="url(#mask-{name})">'
            f'<path d="{d}" fill="{base}" stroke="{base}" stroke-width="{2 * IW}"/>{marks}</g>')


def stack(shapes, over=''):
    contour = ''.join(shape[0] for shape in shapes)
    art = ''.join(shape[1] for shape in shapes) + ''.join(shape[2] for shape in shapes) + over
    return contour, art


PARTS = {}


FAR_FRONT_X = 172
HEAD_SCALE = 0.856
HEAD_PARTS = ('head', 'earL', 'earR', 'eyes', 'lids', 'joy', 'mouth', 'mouthOpen', 'mouthSad')


def part(name, parent, pivot, z, art='', contour='', ink='', hidden=False):
    PARTS[name] = dict(parent=parent, pivot=pivot, z=z, art=art, contour=contour, ink=ink, hidden=hidden)


def scheme(pattern):
    if pattern not in PATTERNS:
        raise SystemExit(f'unknown pattern: {pattern}')
    clear = pattern in ('spots', 'siamese', 'calico')
    base, shade = (FUR, SHADE) if clear else (PATCH, MAIN_SHADE)
    zones = dict(base=base, shade=shade, leg=base, legFar=shade, paw=base, pawFar=shade,
                 tail=(base, PATCH, PATCH), earL=PATCH, earR=PATCH, muzzle=MUZZLE if clear else GREY,
                 headSoft=None, headDark=None, backPatch=None, sidePatch=None, mask=None, bib=None,
                 stripes=False)
    if pattern == 'spots':
        zones.update(earL=GREY, headSoft=GREY, headDark=PATCH, backPatch=PATCH)
    elif pattern == 'plain':
        zones.update(tail=(PATCH, PATCH, PATCH))
    elif pattern == 'tabby':
        zones.update(tail=(PATCH, PATCH, PATCH), stripes=True)
    elif pattern == 'siamese':
        zones.update(leg=PATCH, legFar=MAIN_SHADE, paw=PATCH, pawFar=MAIN_SHADE, tail=(GREY, PATCH, PATCH), mask=GREY)
    elif pattern == 'tuxedo':
        zones.update(tail=(PATCH, PATCH, PATCH), paw=FUR, pawFar=SHADE, muzzle=FUR, bib=FUR)
    elif pattern == 'calico':
        zones.update(tail=(FUR, SECOND, PATCH), earL=SECOND, headSoft=SECOND, headDark=PATCH,
                     backPatch=PATCH, sidePatch=SECOND)
    return zones


def cubic(points, t):
    (x0, y0), (x1, y1), (x2, y2), (x3, y3) = points
    u = 1 - t
    x = u ** 3 * x0 + 3 * u * u * t * x1 + 3 * u * t * t * x2 + t ** 3 * x3
    y = u ** 3 * y0 + 3 * u * u * t * y1 + 3 * u * t * t * y2 + t ** 3 * y3
    dx = 3 * u * u * (x1 - x0) + 6 * u * t * (x2 - x1) + 3 * t * t * (x3 - x2)
    dy = 3 * u * u * (y1 - y0) + 6 * u * t * (y2 - y1) + 3 * t * t * (y3 - y2)
    return (x, y), (dx, dy)


def ring(center, direction, half, width=6):
    (x, y), (dx, dy) = center, direction
    length = math.hypot(dx, dy) or 1.0
    nx, ny = -dy / length * half, dx / length * half
    return stroke(f'M {x - nx:.2f} {y - ny:.2f} L {x + nx:.2f} {y + ny:.2f}', width, STRIPE)


def build(pattern='spots'):
    PARTS.clear()
    zones = scheme(pattern)
    stripes = zones['stripes']
    part('cat', None, (200, GROUND), 0)

    tail_width = 26
    segments = [
        ('tail1', 'cat', (290, 352), ((290, 352), (306, 361), (322, 363), (338, 357)), (0.55,)),
        ('tail2', 'tail1', (338, 357), ((338, 357), (356, 351), (366, 337), (362, 318)), (0.55,)),
        ('tail3', 'tail2', (362, 318), ((362, 318), (360, 298), (345, 288), (337, 300)), (0.35,)),
    ]
    for (name, parent, pivot, points, rings), color in zip(segments, zones['tail']):
        (a, b, c, d) = points
        path = f'M {a[0]} {a[1]} C {b[0]} {b[1]}, {c[0]} {c[1]}, {d[0]} {d[1]}'
        contour, ink, fill = limb(path, tail_width, color)
        if stripes:
            fill += ''.join(ring(*cubic(points, t), 9) for t in rings)
        part(name, parent, pivot, -30 if parent == 'cat' else 1, art=fill, contour=contour, ink=ink)

    def hind(x, y, color, paw):
        return [limb(f'M {x} {y} L {x - 50} {y + 9}', 28, color), blob(oval(x - 50, y + 9, 19, 19), paw)]

    def front(x, color, paw):
        shapes = [limb(f'M {x} 285 L {x - 3} 348', 32, color), blob(oval(x - 10, 356, 23, 15), paw)]
        toes = stroke(f'M {x - 22} 361 l 0 7', 3.5) + stroke(f'M {x - 11} 363 l 0 7', 3.5)
        return shapes, toes

    def front_rings(x):
        return ''.join(ring((x - 3 * (y - 285) / 63, y), (-3, 63), 11, 5) for y in (310, 330)) if stripes else ''

    def hind_rings(x, y):
        return ring((x - 25, y + 4.5), (-50, 9), 9, 5) if stripes else ''

    contour, art = stack(hind(252, 342, zones['legFar'], zones['pawFar']))
    part('legHF', 'cat', (252, 342), -20, art, contour)
    shapes, toes = front(FAR_FRONT_X, zones['legFar'], zones['pawFar'])
    contour, art = stack(shapes, toes)
    part('legFF', 'cat', (FAR_FRONT_X, 285), -10, art, contour)

    body = ('M 215 195 C 255 195, 300 250, 306 315 C 310 355, 285 368, 228 368 '
            'C 170 368, 146 355, 150 318 C 154 255, 180 195, 215 195 Z')
    contour, ink, _ = blob(body, zones['shade'])
    marks = f'<ellipse cx="244" cy="266" rx="88" ry="96" fill="{zones["base"]}"/>'
    if zones['bib']:
        marks += f'<ellipse cx="186" cy="262" rx="40" ry="64" fill="{zones["bib"]}"/>'
    if zones['sidePatch']:
        marks += f'<ellipse cx="226" cy="332" rx="36" ry="24" fill="{zones["sidePatch"]}"/>'
    if zones['backPatch']:
        marks += f'<ellipse cx="302" cy="266" rx="30" ry="42" fill="{zones["backPatch"]}"/>'
    if stripes:
        marks += (stroke('M 236 202 C 246 222, 250 238, 248 256', 9, STRIPE)
                  + stroke('M 262 214 C 274 236, 280 254, 278 274', 9, STRIPE)
                  + stroke('M 286 238 C 298 258, 302 278, 298 298', 9, STRIPE))
    art = ink + clipped('body', body, zones['shade'], marks)
    part('body', 'cat', (228, 300), 0, art, contour)

    part('thigh', 'cat', (262, 330), 5, stroke('M 236 336 C 234 302, 262 284, 290 302'))

    leg = zones['leg']
    contour, art = stack(hind(262, 342, leg, zones['paw']),
                         f'<circle cx="262" cy="342" r="19.5" fill="{leg}"/>' + hind_rings(262, 342))
    part('legHN', 'cat', (262, 342), 10, art, contour)
    shapes, toes = front(190, leg, zones['paw'])
    contour, art = stack(shapes, toes + f'<circle cx="190" cy="285" r="21.5" fill="{leg}"/>' + front_rings(190))
    part('legFN', 'cat', (190, 285), 20, art, contour)

    head = ('M 185 66 C 232 66, 276 88, 288 132 C 296 164, 290 196, 268 216 '
            'C 246 236, 214 244, 185 244 C 156 244, 124 236, 102 216 '
            'C 80 196, 74 164, 82 132 C 94 88, 138 66, 185 66 Z')
    dark = ('M 212 40 C 214 86, 228 104, 242 114 C 254 122, 256 138, 253 152 '
            'C 250 172, 264 196, 300 204 L 330 204 L 330 40 Z')
    grey = 'M 62 152 C 94 134, 126 106, 158 62 L 158 40 L 62 40 Z'
    fy = FACE
    nose = (f'M 174 {157 + fy} Q 185 {152 + fy} 196 {157 + fy} Q 197 {166 + fy} 185 {172 + fy} '
            f'Q 173 {166 + fy} 174 {157 + fy} Z')
    contour, ink, _ = blob(head, zones['base'])
    marks = f'<ellipse cx="185" cy="{185 + fy}" rx="52" ry="27" fill="{zones["muzzle"]}"/>'
    if zones['mask']:
        marks += f'<ellipse cx="185" cy="188" rx="64" ry="44" fill="{zones["mask"]}"/>'
    if zones['headSoft']:
        marks += f'<path d="{grey}" fill="{zones["headSoft"]}"/>'
    if zones['headDark']:
        marks += f'<path d="{dark}" fill="{zones["headDark"]}"/>'
    if stripes:
        marks += ''.join(stroke(d, 6, STRIPE) for d in (
            'M 163 78 L 168 104', 'M 185 74 L 185 102', 'M 207 78 L 202 104',
            'M 84 150 L 112 156', 'M 86 166 L 110 168', 'M 286 150 L 258 156', 'M 284 166 L 260 168'))
    art = (ink + clipped('head', head, zones['base'], marks) +
           f'<path d="{nose}" fill="{NOSE}" stroke="{NOSE_INK}" stroke-width="2.5" stroke-linejoin="round"/>')
    part('head', 'cat', (200, 222), 30, art, contour)

    def ear(d, inner, color):
        contour, ink, fill = blob(d, color)
        return contour, ink + fill + f'<path d="{inner}" fill="{EAR_IN}" stroke="{EAR_IN}" stroke-width="8" stroke-linejoin="round"/>'

    contour, art = ear('M 88 130 L 96 40 Q 100 30 111 36 L 170 80 Z', 'M 105 102 L 108 60 L 140 84 Z', zones['earL'])
    part('earL', 'head', (125, 100), -2, art, contour)
    contour, art = ear('M 282 130 L 274 40 Q 270 30 259 36 L 200 80 Z', 'M 265 102 L 262 60 L 230 84 Z', zones['earR'])
    part('earR', 'head', (245, 100), -1, art, contour)

    def eye(cx, cy):
        return (f'<circle cx="{cx}" cy="{cy}" r="13.5" fill="{EYE}"/>'
                f'<circle cx="{cx - 4.5}" cy="{cy - 4.5}" r="4.4" fill="{WHITE}"/>'
                f'<circle cx="{cx + 4.5}" cy="{cy + 5}" r="2" fill="{WHITE}" opacity=".8"/>')

    ey = 140 + fy
    part('eyes', 'head', (185, ey), 1, eye(140, ey) + eye(230, ey))

    def closed(cx, cy):
        return stroke(f'M {cx - 14} {cy - 1} Q {cx} {cy + 12} {cx + 14} {cy - 1}', 5)

    part('lids', 'head', (185, ey), 2, closed(140, ey + 1) + closed(230, ey + 1), hidden=True)

    def joy(cx, cy):
        return stroke(f'M {cx - 14} {cy + 5} Q {cx} {cy - 13} {cx + 14} {cy + 5}', 5)

    part('joy', 'head', (185, ey), 2, joy(140, ey) + joy(230, ey), hidden=True)

    def philtrum(y):
        return stroke(f'M 185 {172 + fy} L 185 {y + fy}', 4)

    my = 186 + fy
    polite = (f'M 142 {178 + fy} Q 145 {190 + fy} 163 {190 + fy} Q 185 {187.5 + fy} 207 {190 + fy} '
              f'Q 225 {190 + fy} 228 {178 + fy}')
    part('mouth', 'head', (185, my), 3, philtrum(188) + stroke(polite))
    part('mouthOpen', 'head', (185, my), 3, philtrum(182) +
         f'<path d="M 168 {184 + fy} Q 185 {178 + fy} 202 {184 + fy} Q 206 {212 + fy} 185 {213 + fy} '
         f'Q 164 {212 + fy} 168 {184 + fy} Z" fill="{MOUTH_IN}" '
         f'stroke="{INK}" stroke-width="4.5" stroke-linejoin="round"/>'
         f'<ellipse cx="185" cy="{204 + fy}" rx="10" ry="6" fill="{TONGUE}"/>', hidden=True)
    part('mouthSad', 'head', (185, my), 3,
         philtrum(184) + stroke(f'M 158 {197 + fy} Q 185 {180 + fy} 212 {197 + fy}'), hidden=True)

    cx, cy = PARTS['head']['pivot']
    for name in HEAD_PARTS:
        spec = PARTS[name]
        for key in ('art', 'contour', 'ink'):
            if spec[key]:
                spec[key] = f'<g transform="matrix({HEAD_SCALE} 0 0 {HEAD_SCALE} {cx * (1 - HEAD_SCALE):.3f} {cy * (1 - HEAD_SCALE):.3f})">{spec[key]}</g>'
        px, py = spec['pivot']
        spec['pivot'] = (round(cx + HEAD_SCALE * (px - cx), 2), round(cy + HEAD_SCALE * (py - cy), 2))


def order():
    done, names = set(), []

    def visit(name):
        if name in done:
            return
        parent = PARTS[name]['parent']
        if parent:
            visit(parent)
        done.add(name)
        names.append(name)

    for name in PARTS:
        visit(name)
    return names


def master_svg():
    width, height = CANVAS
    lines = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">']
    for prefix, key in (('c-', 'contour'), ('i-', 'ink'), ('', 'art')):
        for name in draw_order():
            content = PARTS[name][key]
            if not content:
                continue
            lines.append(f'<g id="{prefix}{name}">{content}</g>')
    lines.append('</svg>')
    return '\n'.join(lines)


def rig_json():
    parts = []
    for name in order():
        spec = PARTS[name]
        entry = {'id': name, 'parent': spec['parent'], 'pivot': list(spec['pivot']), 'z': spec['z']}
        if spec['hidden']:
            entry['o'] = 0
        for key, prefix in (('art', ''), ('ink', 'i-'), ('contour', 'c-')):
            if spec[key]:
                entry[key] = prefix + name
        parts.append(entry)
    return {'canvas': list(CANVAS), 'ground': GROUND, 'parts': parts}


def children(name):
    return sorted((child for child, spec in PARTS.items() if spec['parent'] == name), key=lambda c: PARTS[c]['z'])


def draw_order(key='art'):
    names = []

    def visit(name):
        kids = children(name)
        for kid in kids:
            if PARTS[kid]['z'] < 0:
                visit(kid)
        names.append(name)
        for kid in kids:
            if PARTS[kid]['z'] >= 0:
                visit(kid)

    for name, spec in PARTS.items():
        if spec['parent'] is None:
            visit(name)
    return names


def chain(name):
    names = [name]
    for kid in children(name):
        if PARTS[kid]['ink']:
            names.extend(chain(kid))
    return names


REST = {'r': 0.0, 'x': 0.0, 'y': 0.0, 'sx': 1.0, 'sy': 1.0, 'o': 1.0}
EASES = {
    'lin': lambda t: t,
    'in': lambda t: t * t,
    'out': lambda t: 1 - (1 - t) ** 2,
    'inout': lambda t: 2 * t * t if t < 0.5 else 1 - (-2 * t + 2) ** 2 / 2,
    'sine': lambda t: -(math.cos(math.pi * t) - 1) / 2,
    'cubic': lambda t: 4 * t ** 3 if t < 0.5 else 1 - (-2 * t + 2) ** 3 / 2,
    'outcubic': lambda t: 1 - (1 - t) ** 3,
    'back': lambda t: 1 + 2.70158 * (t - 1) ** 3 + 1.70158 * (t - 1) ** 2,
}


def load_moves():
    with open(os.path.join(SKIN, 'moves.json'), encoding='utf-8') as source:
        return json.load(source)


def base_values(pose):
    values = {}
    for name, spec in PARTS.items():
        values[name] = dict(REST)
        if spec['hidden']:
            values[name]['o'] = 0.0
        values[name].update((pose or {}).get(name, {}))
    return values


def sample(track, key, at, ease):
    points = track[key]
    if isinstance(points, dict):
        wave = list(points['wave'])
        amplitude = wave[0]
        phase = wave[1] if len(wave) > 1 else 0
        cycles = wave[2] if len(wave) > 2 else 1
        return points.get('bias', 0) + amplitude * math.sin(2 * math.pi * (cycles * at - phase))
    times = track.get('at')
    if not times or len(times) != len(points):
        times = [index / (len(points) - 1) if len(points) > 1 else 0.0 for index in range(len(points))]
    if at <= times[0]:
        return points[0]
    for index in range(1, len(points)):
        if at <= times[index]:
            span = times[index] - times[index - 1]
            local = 0.0 if span <= 0 else (at - times[index - 1]) / span
            curve = EASES[track.get('ease', ease)]
            return points[index - 1] + (points[index] - points[index - 1]) * curve(local)
    return points[-1]


def animated(values, animation, at, weight=1.0):
    result = {name: dict(value) for name, value in values.items()}
    ease = animation.get('ease', 'sine')
    for name, track in animation.get('tracks', {}).items():
        if name not in result:
            raise SystemExit(f'animation: unknown part "{name}"')
        for key in ('r', 'x', 'y', 'sx', 'sy', 'o'):
            if key not in track:
                continue
            value = sample(track, key, at, ease)
            if key in ('r', 'x', 'y'):
                result[name][key] += value * weight
            elif key in ('sx', 'sy'):
                factor = (1 + value) if isinstance(track[key], dict) else value
                result[name][key] *= 1 + (factor - 1) * weight
            else:
                result[name][key] += (value - result[name][key]) * weight
    return result


def matrix(spec, value):
    px, py = spec['pivot']
    angle = math.radians(value['r'])
    cos, sin = math.cos(angle), math.sin(angle)
    a, b, c, d = cos * value['sx'], sin * value['sx'], -sin * value['sy'], cos * value['sy']
    e = px + value['x'] - (a * px + c * py)
    f = py + value['y'] - (b * px + d * py)
    return (a, b, c, d, e, f)


def multiply(m, n):
    return (m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1],
            m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3],
            m[0] * n[4] + m[2] * n[5] + m[4], m[1] * n[4] + m[3] * n[5] + m[5])


_serial = [0]


def render(values, offset=(0, 0), flip=False):
    world, opacity = {}, {}
    for name in order():
        spec = PARTS[name]
        local = matrix(spec, values[name])
        parent = spec['parent']
        world[name] = multiply(world[parent], local) if parent else local
        opacity[name] = values[name]['o'] * (opacity[parent] if parent else 1.0)
    _serial[0] += 1
    tag = f'-{_serial[0]}'

    def piece(name, key):
        content = PARTS[name][key]
        if not content or opacity[name] <= 0.004:
            return ''
        content = content.replace('id="mask-', f'id="mask{tag}-').replace('url(#mask-', f'url(#mask{tag}-')
        numbers = ' '.join(f'{number:.4f}' for number in world[name])
        fade = '' if opacity[name] >= 0.996 else f' opacity="{opacity[name]:.3f}"'
        return f'<g transform="matrix({numbers})"{fade}>{content}</g>'

    names = draw_order()
    out = [piece(name, 'contour') for name in names]
    for name in names:
        spec = PARTS[name]
        parent = spec['parent']
        if spec['ink'] and not (parent and PARTS[parent]['ink']):
            out.extend(piece(member, 'ink') for member in chain(name))
        out.append(piece(name, 'art'))
    body = ''.join(out)
    if flip:
        body = f'<g transform="translate({CANVAS[0]},0) scale(-1,1)">{body}</g>'
    return f'<g transform="translate({offset[0]},{offset[1]})">{body}</g>'


def to_png(svg, target, width, background=None):
    temporary = target + '.svg'
    with open(temporary, 'w', encoding='utf-8') as output:
        output.write(dress(svg))
    command = ['gjs', '-m', os.path.join(HERE, 'svg2png.js'), temporary, target, str(width)]
    if background:
        command.append(background)
    drawn = subprocess.run(command, capture_output=True, text=True)
    if drawn.returncode != 0:
        sys.exit(f'gjs could not draw {target}.\n{drawn.stderr.strip()}')
    os.remove(temporary)


def sheet(cells, target, scale=0.5, background='#22406e', labels=None, columns=None):
    width, height = CANVAS
    columns = columns or len(cells)
    rows = math.ceil(len(cells) / columns)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{columns * width}" height="{rows * height}" '
           f'viewBox="0 0 {columns * width} {rows * height}">',
           f'<rect width="100%" height="100%" fill="{background}"/>']
    for index, values in enumerate(cells):
        x, y = (index % columns) * width, (index // columns) * height
        out.append(f'<line x1="{x + 20}" y1="{y + GROUND + 14}" x2="{x + width - 20}" y2="{y + GROUND + 14}" '
                   f'stroke="#ffffff" stroke-opacity=".18" stroke-width="2"/>')
        out.append(render(values, (x, y)))
        if labels:
            out.append(f'<text x="{x + 12}" y="{y + 26}" font-family="sans-serif" font-size="20" '
                       f'fill="#ffffff" fill-opacity=".8">{labels[index]}</text>')
    out.append('</svg>')
    to_png('\n'.join(out), target, round(columns * width * scale))


ICON_SIZES = (48, 128, 256)
ICON_MARGIN = 0.06


def icon(folder):
    from PIL import Image
    values = base_values(load_moves()['poses']['sit'])
    for name, value in values.items():
        if name not in HEAD_PARTS and name != 'cat':
            value['o'] = 0.0
    drawing = render(values)
    os.makedirs(folder, exist_ok=True)
    probe = os.path.join(folder, '.probe.png')
    width, height = CANVAS
    to_png(f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">{drawing}</svg>',
           probe, width)
    with Image.open(probe) as image:
        left, top, right, bottom = image.getchannel('A').getbbox()
    os.remove(probe)
    side = max(right - left, bottom - top) / (1 - 2 * ICON_MARGIN)
    x, y = (left + right - side) / 2, (top + bottom - side) / 2
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{side:.0f}" height="{side:.0f}" '
           f'viewBox="{x:.1f} {y:.1f} {side:.1f} {side:.1f}">{drawing}</svg>')
    with open(os.path.join(folder, 'pacha.svg'), 'w', encoding='utf-8') as output:
        output.write(dress(svg) + '\n')
    for size in ICON_SIZES:
        to_png(svg, os.path.join(folder, f'pacha-{size}.png'), size)
    print(f'{folder}: pacha.svg and {len(ICON_SIZES)} images')


PATTERN_LABELS = {'spots': 'Patches', 'plain': 'Solid', 'tabby': 'Tabby', 'siamese': 'Siamese',
                  'tuxedo': 'Tuxedo', 'calico': 'Calico'}


def coat_sheet(target, bare=False):
    moves, palettes = load_moves(), coats()
    width, height = CANVAS
    names = list(palettes)
    for poses, suffix, scale in ((('sit',), '', 0.4), (('loaf', 'wave'), '-poses', 0.3)):
        rows = len(PATTERNS) * len(poses)
        out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{len(names) * width}" height="{rows * height}" '
               f'viewBox="0 0 {len(names) * width} {rows * height}">',
               '' if bare else '<rect width="100%" height="100%" fill="#22406e"/>']
        for m, pattern in enumerate(PATTERNS):
            build(pattern)
            for p, pose in enumerate(poses):
                y = (m * len(poses) + p) * height
                for c, coat in enumerate(names):
                    x = c * width
                    out.append(dress(render(base_values(moves['poses'][pose]), (x, y)), coat))
                    if not bare:
                        out.append(f'<text x="{x + 12}" y="{y + 30}" font-family="sans-serif" font-size="26" '
                                   f'fill="#ffffff" fill-opacity=".85">{palettes[coat]["label"]} · {PATTERN_LABELS[pattern]}</text>')
        out.append('</svg>')
        stem, extension = os.path.splitext(target)
        to_png('\n'.join(out), f'{stem}{suffix}{extension}', round(len(names) * width * scale))
        print(f'{stem}{suffix}{extension}: {len(PATTERNS)} patterns × {len(names)} coats, {", ".join(poses)}')
    build('spots')


FADE_IN, FADE_OUT = 0.08, 0.12


class Timeline:
    def __init__(self, moves):
        self.moves = moves
        self.poses = []
        self.shifts = []
        self.plays = []

    def pose(self, at, name, duration=0.25, ease='inout'):
        self.poses.append((at, duration, ease, name))

    def shift(self, at, part, values, duration=0.25, ease='inout'):
        self.shifts.append((at, duration, ease, part, values))

    def play(self, at, name, until=None):
        self.plays.append((at, until, name))

    def _tween(self, at, start, duration, ease):
        if duration <= 0:
            return 1.0 if at >= start else 0.0
        return EASES[ease](min(1.0, max(0.0, (at - start) / duration)))

    @staticmethod
    def _share(key, value, target, amount):
        if key != 'o':
            return amount
        amount = min(1.0, max(0.0, amount))
        return min(1.0, amount * 3) if target < value else max(0.0, amount * 3 - 2)

    def base(self, at):
        target = base_values(self.moves['poses'][self.poses[0][3]])
        origin, start, duration, ease = target, 0.0, 0.0, 'inout'

        def state(moment):
            if duration <= 0 or moment >= start + duration:
                return target
            amount = EASES[ease](min(1.0, max(0.0, (moment - start) / duration)))
            return {part: {key: value + (target[part][key] - value) * self._share(key, value, target[part][key], amount)
                           for key, value in keys.items()}
                    for part, keys in origin.items()}

        for begin, length, curve, name in self.poses[1:]:
            if at < begin:
                break
            origin = state(begin)
            target, start, duration, ease = base_values(self.moves['poses'][name]), begin, length, curve
        return {part: dict(keys) for part, keys in state(at).items()}

    def values(self, at, shifts=True):
        current = self.base(at)
        offsets = {}
        for start, duration, ease, part, values in (self.shifts if shifts else []):
            if at < start:
                continue
            amount = self._tween(at, start, duration, ease)
            state = offsets.setdefault(part, {'x': 0.0, 'y': 0.0, 'r': 0.0, 'sx': 1.0, 'sy': 1.0})
            for key, value in values.items():
                state[key] += (value - state[key]) * amount
        for part, state in offsets.items():
            for key in ('x', 'y', 'r'):
                current[part][key] += state[key]
            for key in ('sx', 'sy'):
                current[part][key] *= state[key]
        for start, until, name in sorted(self.plays, key=lambda play: play[0]):
            animation = self.moves['animations'][name]
            length = animation.get('duration', 400) / 1000
            elapsed = at - start
            if elapsed < 0:
                continue
            weight = 1.0
            if animation.get('loop'):
                weight = min(1.0, elapsed / FADE_IN)
                moment = (elapsed / length) % 1.0
            elif elapsed >= length:
                continue
            else:
                moment = elapsed / length
            if until is not None and at >= until:
                weight *= min(1.0, max(0.0, 1 - (at - until) / FADE_OUT))
            if weight > 0:
                current = animated(current, animation, moment, weight)
        return current


def story(moves):
    line = Timeline(moves)
    home = 100
    line.pose(0, 'sit', 0)
    line.shift(0, 'cat', {'x': home}, 0)
    line.play(0.7, 'blink')
    line.play(0.9, 'tailSwish')
    line.play(2.0, 'earTwitch')
    line.play(2.8, 'blink')
    line.pose(3.3, 'wave', 0.22, 'back')
    line.play(3.3, 'waving', until=5.2)
    line.play(3.6, 'talk')
    line.play(4.5, 'talk')
    line.pose(5.2, 'happy', 0.18)
    line.play(5.35, 'hop')
    line.play(5.95, 'hop')
    line.pose(6.6, 'sit', 0.2)
    line.play(6.9, 'blink')
    line.pose(7.2, 'stand', 0.26, 'back')
    line.play(7.4, 'walk', until=10.0)
    line.shift(7.4, 'cat', {'x': -home}, 2.6, 'lin')
    line.pose(10.0, 'sit', 0.24, 'back')
    line.play(10.4, 'blink')
    line.play(10.6, 'earTwitch')
    line.play(10.9, 'tailSwish')
    line.pose(12.0, 'stand', 0.24, 'back')
    line.shift(12.1, 'cat', {'sx': -1}, 0.16)
    line.play(12.3, 'walk', until=14.9)
    line.shift(12.3, 'cat', {'x': home}, 2.6, 'lin')
    line.shift(14.9, 'cat', {'sx': 1}, 0.16)
    line.pose(15.0, 'sit', 0.24, 'back')
    line.play(15.5, 'blink')
    line.pose(16.3, 'loaf', 0.5, 'inout')
    line.play(16.8, 'snooze', until=21.0)
    line.pose(21.0, 'sit', 0.35, 'back')
    line.play(21.5, 'blink')
    return line, 22.0


def reference(target):
    moves = load_moves()
    line = Timeline(moves)
    commands = [
        (0.0, 'pose', 'sit', 0.0, 'inout'),
        (0.3, 'play', 'blink'), (0.5, 'play', 'tailSwish'), (1.1, 'play', 'earTwitch'),
        (1.6, 'pose', 'wave', 0.22, 'back'), (1.6, 'play', 'waving'), (1.9, 'play', 'talk'),
        (3.0, 'stop', 'waving'), (3.0, 'pose', 'happy', 0.18, 'inout'), (3.15, 'play', 'hop'),
        (3.9, 'pose', 'stand', 0.26, 'back'), (4.1, 'play', 'walk'),
        (5.4, 'stop', 'walk'), (5.4, 'pose', 'sit', 0.24, 'back'),
        (5.5, 'pose', 'loaf', 0.5, 'inout'), (6.0, 'play', 'snooze'),
        (8.2, 'stop', 'snooze'), (8.2, 'pose', 'sit', 0.35, 'back'), (8.3, 'play', 'blink'),
        (8.8, 'pose', 'stand', 0.24, 'back'), (9.0, 'play', 'swat'),
        (9.5, 'pose', 'sitPlay', 0.3, 'out'), (9.8, 'play', 'swatUp'),
        (10.9, 'stop', 'swatUp'), (10.9, 'pose', 'belly', 0.3, 'out'), (11.2, 'play', 'nibble'),
    ]
    for command in commands:
        at, kind, name = command[:3]
        if kind == 'pose':
            line.pose(at, name, command[3], command[4])
        elif kind == 'play':
            line.play(at, name)
        else:
            for index, (start, until, played) in enumerate(line.plays):
                if played == name and until is None:
                    line.plays[index] = (start, at, played)
    names = order()
    samples = []
    for step in range(0, 92):
        at = round(step * 0.137, 3)
        values = line.values(at, shifts=False)
        samples.append({'at': at, 'values': [[round(values[name][key], 5) for key in ('r', 'x', 'y', 'sx', 'sy', 'o')]
                                             for name in names]})
    with open(target, 'w', encoding='utf-8') as output:
        json.dump({'parts': names,
                   'commands': [{'at': c[0], 'kind': c[1], 'name': c[2],
                                 **({'seconds': c[3], 'ease': c[4]} if c[1] == 'pose' else {})} for c in commands],
                   'samples': samples}, output)
        output.write('\n')
    print(f'{target}: {len(commands)} commands, {len(samples)} samples')


def animate(target, line, length, fps=25, scale=0.55, wide=700, top=70, overlay=None, transparent=False):
    from PIL import Image
    count = round(length * fps)
    width, height = CANVAS[0], CANVAS[1] + top
    left = (wide - width) // 2
    per_sheet, columns = 24, 6
    frames = []
    for first in range(0, count, per_sheet):
        batch = range(first, min(count, first + per_sheet))
        rows = math.ceil(len(batch) / columns)
        out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{columns * wide}" height="{rows * height}" '
               f'viewBox="0 0 {columns * wide} {rows * height}">',
               '' if transparent else '<rect width="100%" height="100%" fill="#22406e"/>']
        floor = '' if transparent else f'<rect y="{top + GROUND + 12}" width="{wide}" height="{height - top - GROUND - 12}" fill="#1b3358"/>'
        for slot, index in enumerate(batch):
            x, y = (slot % columns) * wide, (slot // columns) * height
            extra = overlay(index / fps) if overlay else ''
            out.append(f'<svg x="{x}" y="{y}" width="{wide}" height="{height}" viewBox="0 0 {wide} {height}">'
                       + floor + render(line.values(index / fps), (left, top)) + extra + '</svg>')
        out.append('</svg>')
        sheet_file = f'{target}.sheet.png'
        to_png('\n'.join(out), sheet_file, round(columns * wide * scale))
        image = Image.open(sheet_file).convert('RGBA' if transparent else 'RGB')
        cell_w, cell_h = round(wide * scale), round(height * scale)
        for slot in range(len(batch)):
            cx, cy = (slot % columns) * cell_w, (slot // columns) * cell_h
            frames.append(image.crop((cx, cy, cx + cell_w, cy + cell_h)))
        os.remove(sheet_file)
    if transparent:
        save_transparent(target, frames, fps)
        print(f'{target}: {len(frames)} frames, {length:.1f} s, {os.path.getsize(target) // 1024} KB, transparent background')
        return
    sample = frames[::max(1, len(frames) // 16)][:16]
    strip = Image.new('RGB', (sample[0].width, sample[0].height * len(sample)))
    for index, frame in enumerate(sample):
        strip.paste(frame, (0, index * frame.height))
    palette = strip.quantize(colors=128, method=Image.Quantize.MEDIANCUT)
    paletted = [frame.quantize(palette=palette, dither=Image.Dither.NONE) for frame in frames]
    paletted[0].save(target, save_all=True, append_images=paletted[1:], duration=round(1000 / fps), loop=0,
                     optimize=False, disposal=1)
    print(f'{target}: {len(frames)} frames, {length:.1f} s, {os.path.getsize(target) // 1024} KB')


def save_transparent(target, frames, fps):
    from PIL import Image
    key = 255
    flat, holes = [], []
    for frame in frames:
        alpha = frame.getchannel('A')
        white = Image.new('RGB', frame.size, (255, 255, 255))
        white.paste(frame.convert('RGB'), mask=alpha)
        flat.append(white)
        holes.append(alpha.point(lambda value: 255 if value < 96 else 0))
    sample = flat[::max(1, len(flat) // 16)][:16]
    strip = Image.new('RGB', (sample[0].width, sample[0].height * len(sample)))
    for index, frame in enumerate(sample):
        strip.paste(frame, (0, index * frame.height))
    palette = strip.quantize(colors=key, method=Image.Quantize.MEDIANCUT)
    colors = (palette.getpalette() + [0] * 768)[:key * 3] + [255, 0, 255]
    paletted = []
    for image, hole in zip(flat, holes):
        indexed = image.quantize(palette=palette, dither=Image.Dither.NONE)
        indexed.putpalette(colors)
        indexed.paste(key, mask=hole)
        paletted.append(indexed)
    paletted[0].save(target, save_all=True, append_images=paletted[1:], duration=round(1000 / fps), loop=0,
                     optimize=False, disposal=2, transparency=key)


def demo(target, fps=25, scale=0.55, wide=700, top=70):
    line, length = story(load_moves())
    animate(target, line, length, fps, scale, wide, top)


def scene_rest(line):
    line.pose(0, 'sit', 0)
    line.play(0.5, 'blink')
    line.play(1.0, 'tailSwish')
    line.play(2.2, 'earTwitch')
    line.play(2.8, 'headTilt')
    line.play(3.9, 'blink')
    return 4.6, None


def scene_call(line):
    line.pose(0, 'sit', 0)
    line.pose(0.3, 'wave', 0.22, 'back')
    line.play(0.4, 'waving', until=3.0)
    line.play(0.6, 'talk')
    line.play(1.8, 'talk')
    line.pose(3.3, 'sit', 0.25, 'back')
    return 4.2, None


def scene_joy(line):
    line.pose(0, 'sit', 0)
    line.pose(0.2, 'happy', 0.18)
    line.play(0.35, 'hop')
    line.play(0.95, 'hop')
    line.pose(2.2, 'sit', 0.2)
    return 3.0, None


def scene_sleep(line):
    line.pose(0, 'sit', 0)
    line.play(0.3, 'blink')
    line.pose(0.8, 'loaf', 0.5, 'inout')
    line.play(0.8, 'plop')
    line.play(1.4, 'snooze', until=5.2)
    return 5.2, None


def scene_laser(line, left=170, top=70):
    line.pose(0, 'sit', 0)
    line.shift(0, 'cat', {'x': -130}, 0)
    line.pose(0.5, 'stand', 0.22, 'out')
    line.play(0.6, 'walk', until=1.6)
    line.shift(0.6, 'cat', {'x': 60}, 1.0, 'lin')
    line.pose(1.7, 'crouch', 0.16, 'out')
    line.play(1.9, 'wiggle')
    line.pose(2.5, 'stand', 0.1, 'out')
    line.play(2.5, 'pounce')
    line.shift(2.5, 'cat', {'x': 165}, 0.32, 'lin')
    line.shift(2.5, 'cat', {'y': -55}, 0.16, 'out')
    line.shift(2.66, 'cat', {'y': 0}, 0.16, 'in')
    line.shift(3.4, 'cat', {'sx': -1}, 0.16)
    line.play(3.5, 'run', until=4.5)
    line.shift(3.5, 'cat', {'x': -90}, 1.0, 'lin')
    line.pose(4.6, 'crouch', 0.16, 'out')
    line.play(4.8, 'wiggle')

    def dot(at):
        if at < 0.4 or 2.75 <= at < 3.3:
            return ''
        x = left + 200 + (190 if at < 2.75 else -205)
        y = top + GROUND - 8
        return (f'<circle cx="{x}" cy="{y}" r="30" fill="#ff2d2d" fill-opacity=".2"/>'
                f'<circle cx="{x}" cy="{y}" r="14" fill="#ff2d2d"/><circle cx="{x - 4}" cy="{y - 4}" r="4" fill="#fff" fill-opacity=".85"/>')
    return 5.4, dot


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


def yarn_svg(cx, cy, radius, angle):
    clip = f'yarn{_serial[0]}-{int(cx * 10)}-{int(cy * 10)}'
    _serial[0] += 1
    disc, under, strands, over = yarn_pieces(radius, angle, clip)
    return f'<g transform="translate({cx:.1f},{cy:.1f})">{disc}{under}{strands}{over}</g>'


def yarn_skin():
    centre = 40
    disc, under, strands, over = yarn_pieces(YARN_RADIUS, 0.0, 'yarn-disc')
    groups = ''.join(f'<g id="yarn-{name}" transform="translate({centre},{centre})">{body}</g>'
                     for name, body in (('under', under), ('strands', strands), ('over', over)))
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{2 * centre}" height="{2 * centre}" viewBox="0 0 {2 * centre} {2 * centre}">'
            f'<g transform="translate({centre},{centre})">{disc}</g>{groups}</svg>')

def locate(values, name, point):
    chain = []
    part_name = name
    while part_name:
        chain.append(part_name)
        part_name = PARTS[part_name]['parent']
    m = (1, 0, 0, 1, 0, 0)
    for part_name in reversed(chain):
        m = multiply(m, matrix(PARTS[part_name], values[part_name]))
    x, y = point
    return m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]


def paw_tip(line, name, at):
    px, py = PARTS[name]['pivot']
    return locate(line.values(at, shifts=False), name, (px, py + 84))


def scene_yarn(line, left=170, top=70):
    line.pose(0, 'stand', 0)
    line.shift(0, 'cat', {'x': 130}, 0)
    line.play(0.2, 'walk', until=1.2)
    line.shift(0.2, 'cat', {'x': 0}, 1.0, 'lin')
    line.play(1.25, 'swat')
    line.pose(1.9, 'sitPlay', 0.3, 'out')
    line.play(2.2, 'swatUp', until=5.2)
    line.pose(5.3, 'stand', 0.3, 'back')
    line.play(5.7, 'swat')
    floor = GROUND - YARN_RADIUS
    near, far = paw_tip(line, 'legFN', 3.4), paw_tip(line, 'legFF', 3.7)
    contacts = [(near[0] - 4, near[1] - YARN_RADIUS + 6), (far[0] - 4, far[1] - YARN_RADIUS + 6)]
    hop = 48

    def ease(start, end, t0, t1, at):
        if at <= t0:
            return start
        if at >= t1:
            return end
        share = (at - t0) / (t1 - t0)
        return start + (end - start) * (1 - (1 - share) ** 2)

    def where(at):
        if at < 1.35:
            return ease(-60, 40, 0.0, 1.0, at), floor
        if at < 1.9:
            return ease(40, 58, 1.35, 1.8, at), floor
        if at < 2.2:
            share = (at - 1.9) / 0.3
            return 58 + (contacts[0][0] - 58) * share, floor + (contacts[0][1] - floor) * share
        if at < 5.2:
            beats = (at - 2.2) / 0.3
            index = int(beats)
            share = beats - index
            start, end = contacts[index % 2], contacts[(index + 1) % 2]
            return start[0] + (end[0] - start[0]) * share, start[1] + (end[1] - start[1]) * share - 4 * hop * share * (1 - share)
        if at < 5.5:
            share = (at - 5.2) / 0.3
            return contacts[0][0] + (58 - contacts[0][0]) * share, contacts[0][1] + (floor - contacts[0][1]) * share * share
        return ease(58, -140, 5.8, 6.6, at), floor

    def ball(at):
        x, y = where(at)
        return yarn_svg(left + x, top + y, YARN_RADIUS, x / YARN_RADIUS)
    return 6.8, ball


def scene_carried(line, left=170, top=200):
    line.pose(0, 'sit', 0)
    line.play(0.3, 'blink')
    line.pose(0.8, 'held', 0.15, 'out')
    line.shift(0.8, 'cat', {'y': -130}, 0.25, 'out')
    line.play(0.8, 'dangle', until=2.9)
    line.shift(2.9, 'cat', {'y': 0}, 0.34, 'in')
    line.pose(3.24, 'crouch', 0.1, 'out')
    line.pose(3.5, 'sit', 0.25, 'back')
    line.play(3.9, 'blink')

    def hand(at):
        if not 0.8 <= at < 2.9:
            return ''
        lift = 130 * Timeline._tween(None, at, 0.8, 0.25, 'out')
        x, y = left + 200, top + 54 - lift
        ink, skin = '#2a2226', '#fff7f0'
        fingers = ''.join(f'<rect x="{-42 + 21 * i}" y="-6" width="21" height="34" rx="10" fill="{skin}" stroke="{ink}" stroke-width="5"/>'
                          for i in range(4))
        return (f'<g transform="translate({x:.1f},{y:.1f})">'
                f'<rect x="-46" y="-52" width="92" height="64" rx="26" fill="{skin}" stroke="{ink}" stroke-width="5"/>'
                f'<ellipse cx="-50" cy="-12" rx="14" ry="22" transform="rotate(-25 -50 -12)" fill="{skin}" stroke="{ink}" stroke-width="5"/>'
                f'{fingers}</g>')
    return 4.4, hand


def scene_purr(line, left=170, top=70):
    line.pose(0, 'sit', 0)
    line.play(0.25, 'blink')
    line.pose(0.8, 'happy', 0.18)
    line.play(0.8, 'purr', until=3.6)
    line.pose(3.7, 'sit', 0.25)
    line.play(4.1, 'blink')

    def hand(at):
        if not 0.4 <= at < 3.5:
            return ''
        arrive = Timeline._tween(None, at, 0.4, 0.3, 'out')
        leave = Timeline._tween(None, at, 3.2, 0.3, 'in')
        stroke = math.sin(2 * math.pi * (at - 0.7) / 0.9) if at > 0.7 else 0.0
        x = left + 192 + 46 * stroke
        y = top + 58 - 70 * (1 - arrive) - 70 * leave
        ink, skin = '#2a2226', '#fff7f0'
        fingers = ''.join(f'<rect x="{-42 + 21 * i}" y="-6" width="21" height="34" rx="10" fill="{skin}" stroke="{ink}" stroke-width="5"/>'
                          for i in range(4))
        return (f'<g transform="translate({x:.1f},{y:.1f})">'
                f'<rect x="-46" y="-52" width="92" height="64" rx="26" fill="{skin}" stroke="{ink}" stroke-width="5"/>'
                f'<ellipse cx="-50" cy="-12" rx="14" ry="22" transform="rotate(-25 -50 -12)" fill="{skin}" stroke="{ink}" stroke-width="5"/>'
                f'{fingers}</g>')
    return 4.6, hand

SCENES = {'rest': (scene_rest, 70), 'call': (scene_call, 70), 'joy': (scene_joy, 70),
          'sleep': (scene_sleep, 70), 'laser': (scene_laser, 70), 'carried': (scene_carried, 200),
          'yarn': (scene_yarn, 70), 'purr': (scene_purr, 70)}


def gifs(folder, names=(), fps=20, scale=0.5, wide=740):
    os.makedirs(folder, exist_ok=True)
    moves = load_moves()
    for name in names:
        if name not in SCENES:
            raise SystemExit(f'unknown scene: {name}')
    for name, (scene, top) in SCENES.items():
        if names and name not in names:
            continue
        line = Timeline(moves)
        left = (wide - CANVAS[0]) // 2
        length, overlay = scene(line, left, top) if scene in (scene_laser, scene_carried, scene_yarn, scene_purr) else scene(line)
        animate(os.path.join(folder, f'{name}.gif'), line, length, fps, scale, wide, top, overlay, transparent=True)


def main():
    build()
    command = sys.argv[1] if len(sys.argv) > 1 else ''
    if command == 'write':
        os.makedirs(os.path.join(SKIN, 'patterns'), exist_ok=True)
        rig = None
        for pattern in PATTERNS:
            build(pattern)
            if rig is None:
                rig = rig_json()
            elif rig_json() != rig:
                raise SystemExit(f'pattern "{pattern}" changes the puppet parts: rig.json must be the same for all')
            with open(os.path.join(SKIN, 'patterns', f'{pattern}.svg'), 'w', encoding='utf-8') as output:
                output.write(master_svg() + '\n')
        build('spots')
        with open(os.path.join(SKIN, 'cat.svg'), 'w', encoding='utf-8') as output:
            output.write(dress(master_svg(), 'taupe') + '\n')
        with open(os.path.join(SKIN, 'rig.json'), 'w', encoding='utf-8') as output:
            json.dump(rig, output, indent=1, ensure_ascii=False)
            output.write('\n')
        with open(os.path.join(SKIN, 'yarn.svg'), 'w', encoding='utf-8') as output:
            output.write(dress(yarn_skin(), 'taupe') + '\n')
        with open(os.path.join(SKIN, 'icons.svg'), 'w', encoding='utf-8') as output:
            output.write(dress(icons_skin(), 'taupe') + '\n')
        print(f'{len(PARTS)} parts, {len(PATTERNS)} patterns written to {SKIN}')
    elif command == 'coats':
        coat_sheet(sys.argv[2], bare='--bare' in sys.argv[3:])
    elif command == 'icon':
        icon(sys.argv[2])
    elif command == 'gifs':
        gifs(sys.argv[2], sys.argv[3:])
    elif command == 'sheet':
        moves = load_moves()
        names = sys.argv[3:] or list(moves['poses'])
        for name in names:
            if name not in moves['poses']:
                raise SystemExit(f'unknown pose: {name}')
        sheet([base_values(moves['poses'][name]) for name in names], sys.argv[2], labels=names,
              columns=min(len(names), 5))
        print(f'{sys.argv[2]}: {len(names)} poses')
    elif command == 'film':
        moves = load_moves()
        arguments = sys.argv[2:]
        frames, pose, gif = 12, None, False
        for flag in ('--images', '--pose'):
            if flag in arguments:
                position = arguments.index(flag)
                value = arguments[position + 1]
                del arguments[position:position + 2]
                if flag == '--images':
                    frames = int(value)
                else:
                    pose = value
        if '--gif' in arguments:
            arguments.remove('--gif')
            gif = True
        name, target = arguments[0], arguments[1]
        animation = moves['animations'][name]
        pose = pose or animation.get('pose') or moves.get('rest', 'sit')
        values = base_values(moves['poses'][pose])
        steps = [index / (frames - 1) for index in range(frames)] if frames > 1 else [0.0]
        cells = [animated(values, animation, at) for at in steps]
        sheet(cells, target, scale=0.4, labels=[f'{round(at * animation.get("duration", 400))} ms' for at in steps],
              columns=min(frames, 6))
        if gif:
            from PIL import Image
            images = []
            for index, cell in enumerate(cells[:-1] if animation.get('loop') else cells):
                frame = f'{target}.{index}.png'
                sheet([cell], frame, scale=0.6)
                images.append(Image.open(frame).convert('P', palette=Image.Palette.ADAPTIVE))
                os.remove(frame)
            duration = max(20, round(animation.get('duration', 400) / max(1, len(images))))
            images[0].save(os.path.splitext(target)[0] + '.gif', save_all=True, append_images=images[1:],
                           duration=duration, loop=0)
        print(f'{target}: {name}, {frames} frames')
    elif command == 'demo':
        demo(sys.argv[2])
    elif command == 'reference':
        reference(sys.argv[2])
    else:
        raise SystemExit(USAGE)


if __name__ == '__main__':
    main()
