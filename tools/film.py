#!/usr/bin/env python3
"""Assemble les images prises par tests/shell/demo.js en une image animée (GIF).

Usage :
    python3 tools/film.py DOSSIER_DES_IMAGES sortie.gif [--largeur 640]

Le dossier doit contenir frames.json (nom et heure de chaque image) et les PNG.
Seul le coin bas-droit de l'écran est gardé : c'est là que vit le chat.
"""
import argparse
import json
import os
import sys

from PIL import Image

# Zone gardée, en points de l'écran de test (1280 x 720) : gauche, haut, droite, bas.
REGION = (440, 300, 1280, 720)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('folder')
    parser.add_argument('target')
    parser.add_argument('--largeur', type=int, default=640, help='largeur de l\'image animée (défaut : 640)')
    args = parser.parse_args()

    with open(os.path.join(args.folder, 'frames.json'), encoding='utf-8') as source:
        frames = json.load(source)
    if len(frames) < 2:
        raise SystemExit('Pas assez d\'images.')

    height = round(args.largeur * (REGION[3] - REGION[1]) / (REGION[2] - REGION[0]))
    images = []
    for frame in frames:
        image = Image.open(os.path.join(args.folder, frame['name'] + '.png')).convert('RGB')
        images.append(image.crop(REGION).resize((args.largeur, height), Image.LANCZOS))

    # Une seule palette pour toutes les images, tirée d'un échantillon : sans cela
    # les couleurs trembleraient d'une image à l'autre.
    sample = images[::max(1, len(images) // 16)][:16]
    sheet = Image.new('RGB', (args.largeur, height * len(sample)))
    for index, image in enumerate(sample):
        sheet.paste(image, (0, index * height))
    palette = sheet.quantize(colors=255, method=Image.Quantize.MEDIANCUT)
    paletted = [image.quantize(palette=palette, dither=Image.Dither.NONE) for image in images]

    # Durée de chaque image : l'écart jusqu'à la suivante (le GIF compte en centièmes de
    # seconde). Quand rien ne bouge, les images se suivent et se ressemblent : une seule
    # est gardée, qui dure le temps de toutes.
    kept, durations = [], []
    for index, frame in enumerate(frames):
        following = frames[index + 1]['at'] if index + 1 < len(frames) else frame['at'] + 1500
        lasts = following - frame['at']
        if kept and paletted[index].tobytes() == kept[-1].tobytes():
            durations[-1] += lasts
        else:
            kept.append(paletted[index])
            durations.append(lasts)
    durations = [max(20, round(lasts / 10) * 10) for lasts in durations]

    kept[0].save(args.target, save_all=True, append_images=kept[1:], duration=durations,
                 loop=0, optimize=False, disposal=1)
    seconds = sum(durations) / 1000
    print(f"{args.target} : {len(kept)} images gardées sur {len(frames)}, {seconds:.1f} s, {os.path.getsize(args.target) // 1024} Ko")


if __name__ == '__main__':
    sys.exit(main())
