#!/usr/bin/env python3
import json
import sys
from pathlib import Path

from PIL import Image, ImageChops

CELL = 8
MIN_PIXELS = 6
GAP_CELLS = 6
TOP_BAR = 40
DOT = 40


def blobs(frame, background):
    diff = ImageChops.difference(frame.convert('RGB'), background.convert('RGB')).convert('L')
    mask = diff.point(lambda value: 255 if value > 40 else 0)
    width, height = mask.size
    cols, rows = (width + CELL - 1) // CELL, (height + CELL - 1) // CELL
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
    background = Image.open(folder / 'background.png')
    films = json.loads((folder / 'films.json').read_text())
    doubled = 0
    for film in films['films']:
        origin = film.get('pressed', film.get('released'))
        seen_at, longest, missing = None, 0, False
        for frame in film['frames']:
            found = [blob for blob in blobs(Image.open(folder / f"{frame['name']}.png"), background)
                     if blob['cells'] >= 4 and blob['y'] + blob['height'] > TOP_BAR]
            if film['phase'] in ('laser', 'end'):
                found = [blob for blob in found if blob['width'] > DOT or blob['height'] > DOT]
            if film['phase'] == 'yarn':
                found = [blob for blob in found if blob['height'] > DOT]
            if found:
                if missing and seen_at is not None:
                    longest = max(longest, frame['at'] - seen_at)
                seen_at, missing = frame['at'], False
            else:
                missing = True
            if len(found) > 1:
                doubled += 1
                window = frame['window']
                print(f"{frame['name']} (+{frame['at'] - origin} ms, window {window}): {len(found)} cats: {found}")
        print(f"{film['phase']} {film['round']}: {len(film['frames'])} frames, cat missing for at most {longest} ms (between two frames where it is seen)")
    print(f'{doubled} frame(s) with one cat too many')
    return 1 if doubled else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1]))
