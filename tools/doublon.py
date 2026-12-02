#!/usr/bin/env python3
"""Cherche, dans les images filmées par tests/shell/natif-prise.js, un chat en trop.

    python3 -I tools/doublon.py DOSSIER/out

Ce qui diffère du fond (fond.png) est le chat. On découpe l'écran en carreaux de 8 pixels ;
les carreaux touchés et voisins forment des taches. Plus d'une tache, loin l'une de l'autre,
c'est un doublon. Rend 1 s'il y en a un, 0 sinon.
"""
import json
import sys
from pathlib import Path

from PIL import Image, ImageChops

CELL = 8
# Un carreau compte s'il a au moins ce nombre de pixels changés (le bruit de compression, les
# bords adoucis, ne font pas une tache).
MIN_PIXELS = 6
# Deux taches plus proches que cela sont un seul chat (oreille, queue détachées).
GAP_CELLS = 6
TOP_BAR = 40
# Le point rouge et son halo, en pixels (avec la marge des carreaux).
DOT = 40


def blobs(frame, background):
    diff = ImageChops.difference(frame.convert('RGB'), background.convert('RGB')).convert('L')
    mask = diff.point(lambda value: 255 if value > 40 else 0)
    width, height = mask.size
    cols, rows = (width + CELL - 1) // CELL, (height + CELL - 1) // CELL
    # Somme par carreau : réduire l'image fait la moyenne, on la retourne en compte.
    small = mask.resize((cols, rows), Image.BOX)
    hot = {(x, y) for y in range(rows) for x in range(cols) if small.getpixel((x, y)) * CELL * CELL / 255 >= MIN_PIXELS}
    found = []
    while hot:
        seed = hot.pop()
        group, todo = [seed], [seed]
        while todo:
            x, y = todo.pop()
            for dx in range(-GAP_CELLS, GAP_CELLS + 1):
                for dy in range(-GAP_CELLS, GAP_CELLS + 1):
                    near = (x + dx, y + dy)
                    if near in hot:
                        hot.remove(near)
                        group.append(near)
                        todo.append(near)
        xs, ys = [x for x, _ in group], [y for _, y in group]
        found.append({'x': min(xs) * CELL, 'y': min(ys) * CELL, 'width': (max(xs) - min(xs) + 1) * CELL,
                      'height': (max(ys) - min(ys) + 1) * CELL, 'cells': len(group)})
    return sorted(found, key=lambda blob: -blob['cells'])


def main(folder):
    folder = Path(folder)
    background = Image.open(folder / 'fond.png')
    films = json.loads((folder / 'films.json').read_text())
    doubled = 0
    for film in films['films']:
        origin = film.get('pressed', film.get('released'))
        # Le chat absent de toutes les images entre deux où il est vu : combien de temps.
        seen_at, longest, missing = None, 0, False
        for frame in film['frames']:
            # La barre du haut change d'elle-même (survol, horloge) : ce n'est pas un chat.
            found = [blob for blob in blobs(Image.open(folder / f"{frame['name']}.png"), background)
                     if blob['cells'] >= 4 and blob['y'] + blob['height'] > TOP_BAR]
            # Pendant le laser, le point rouge fait une petite tache à part : ce n'est pas un chat.
            if film['phase'] in ('laser', 'fin'):
                found = [blob for blob in found if blob['width'] > DOT or blob['height'] > DOT]
            if found:
                if missing and seen_at is not None:
                    longest = max(longest, frame['at'] - seen_at)
                seen_at, missing = frame['at'], False
            else:
                missing = True
            if len(found) > 1:
                doubled += 1
                window = frame['window']
                print(f"{frame['name']} (+{frame['at'] - origin} ms, fenêtre {window}) : {len(found)} chats : {found}")
        print(f"{film['phase']} {film['round']} : {len(film['frames'])} images ; chat disparu au plus {longest} ms (entre deux images où il est vu)")
    print(f'{doubled} image(s) avec un chat en trop')
    return 1 if doubled else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1]))
