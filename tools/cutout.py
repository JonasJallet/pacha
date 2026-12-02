#!/usr/bin/env python3
"""Fabrique un portrait « autocollant » pour le chat à partir d'une image de meme.

L'image de départ doit montrer le chat sur un fond clair et sans couleur
(blanc, gris très clair, damier de fausse transparence).

Étapes : repérer le fond, garder le sujet, lui ajouter un liseré blanc et une
ombre légère, recadrer en carré, réduire. Seule dépendance : Pillow.

Exemple :
    python3 tools/cutout.py mon-meme.jpg extension/images/grognon.png
"""
import argparse
import sys

from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter

WORK = 720  # taille de travail en pixels : contour net, calcul rapide


def fit_on_white(image, size):
    """Ramène l'image dans un carré blanc de `size` pixels, sans la déformer."""
    image = image.convert('RGB')
    image.thumbnail((size, size), Image.LANCZOS)
    canvas = Image.new('RGB', (size, size), (255, 255, 255))
    canvas.paste(image, ((size - image.width) // 2, (size - image.height) // 2))
    return canvas


def subject_mask(rgb, light, neutral):
    """Masque du sujet : 255 sur le chat, 0 sur le fond."""
    r, g, b = rgb.split()
    darkest = ImageChops.darker(ImageChops.darker(r, g), b)
    lightest = ImageChops.lighter(ImageChops.lighter(r, g), b)
    spread = ImageChops.subtract(lightest, darkest)
    is_light = darkest.point(lambda v: 255 if v >= light else 0)
    is_grey = spread.point(lambda v: 255 if v <= neutral else 0)
    background_like = ImageChops.multiply(is_light, is_grey)
    sure = ImageChops.invert(background_like)
    # Fermeture : bouche les zones de poil très clair collées au bord.
    sure = sure.filter(ImageFilter.MaxFilter(15)).filter(ImageFilter.MinFilter(15))
    # Le dehors est ce qu'on atteint depuis le coin sans traverser le sujet.
    width, height = sure.size
    canvas = Image.new('L', (width + 2, height + 2), 0)
    canvas.paste(sure, (1, 1))
    ImageDraw.floodfill(canvas, (0, 0), 128)
    inside = canvas.crop((1, 1, width + 1, height + 1)).point(lambda v: 0 if v == 128 else 255)
    # Ouverture : retire les grains isolés.
    return inside.filter(ImageFilter.MinFilter(7)).filter(ImageFilter.MaxFilter(7))


def make_sticker(rgb, inside, border):
    """Sujet détouré, entouré d'un liseré blanc de `border` pixels."""
    soft = inside.filter(ImageFilter.GaussianBlur(1.2))
    grown = inside.filter(ImageFilter.GaussianBlur(border / 1.7)).point(lambda v: 255 if v > 10 else 0)
    outline = grown.filter(ImageFilter.GaussianBlur(1.4))
    white = Image.new('RGB', rgb.size, (255, 255, 255))
    sticker = Image.composite(rgb, white, soft).convert('RGBA')
    sticker.putalpha(outline)
    return sticker


def add_shadow(sticker, offset, blur, strength):
    """Pose une ombre douce sous l'autocollant."""
    pad = blur * 3
    size = (sticker.width + 2 * pad, sticker.height + 2 * pad)
    alpha = sticker.getchannel('A')
    shade = Image.new('L', size, 0)
    shade.paste(alpha, (pad, pad + offset))
    shade = shade.filter(ImageFilter.GaussianBlur(blur)).point(lambda v: int(v * strength))
    shadow = Image.new('RGBA', size, (16, 18, 28, 0))
    shadow.putalpha(shade)
    canvas = Image.new('RGBA', size, (0, 0, 0, 0))
    canvas = Image.alpha_composite(canvas, shadow)
    canvas.alpha_composite(sticker, (pad, pad))
    return canvas


def square_crop(image):
    """Recadre au plus près, puis complète en carré (centré, calé en bas)."""
    box = image.getchannel('A').point(lambda v: 255 if v > 6 else 0).getbbox()
    if box is None:
        raise SystemExit('Aucun sujet trouvé : le fond est-il bien clair et sans couleur ?')
    image = image.crop(box)
    side = max(image.size)
    canvas = Image.new('RGBA', (side, side), (0, 0, 0, 0))
    canvas.alpha_composite(image, ((side - image.width) // 2, side - image.height))
    return canvas


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('source', help='image de départ (fond clair)')
    parser.add_argument('target', help='PNG produit')
    parser.add_argument('--size', type=int, default=256, help='côté du PNG produit, en pixels (défaut : 256)')
    parser.add_argument('--border', type=float, default=0.03, help='liseré, en part de la largeur (défaut : 0.03)')
    parser.add_argument('--light', type=int, default=236, help='un pixel plus clair que ce seuil peut être du fond')
    parser.add_argument('--neutral', type=int, default=9, help='écart maximal entre rouge, vert et bleu pour du fond')
    parser.add_argument('--preview', help='écrit aussi un aperçu sur fond coloré')
    parser.add_argument('--sick', action='store_true', help='version pâle et verdâtre, pour le chat malade')
    args = parser.parse_args()

    rgb = fit_on_white(Image.open(args.source), WORK)
    inside = subject_mask(rgb, args.light, args.neutral)
    covered = inside.histogram()[255] / (WORK * WORK)
    if not 0.03 < covered < 0.9:
        raise SystemExit(f'Détourage douteux : le sujet couvre {covered:.0%} de l\'image.')
    if args.sick:
        pale = ImageEnhance.Color(rgb).enhance(0.3)
        rgb = Image.blend(pale, Image.new('RGB', rgb.size, (150, 190, 150)), 0.25)
    sticker = make_sticker(rgb, inside, max(2, round(WORK * args.border)))
    sticker = square_crop(add_shadow(sticker, offset=5, blur=7, strength=0.42))
    sticker = sticker.resize((args.size, args.size), Image.LANCZOS)
    sticker.save(args.target, optimize=True)

    if args.preview:
        back = Image.new('RGBA', (args.size * 2, args.size + 40), (52, 73, 94, 255))
        ImageDraw.Draw(back).rectangle((args.size, 0, args.size * 2, args.size + 40), fill=(236, 240, 241, 255))
        back.alpha_composite(sticker, (0, 20))
        back.alpha_composite(sticker, (args.size, 20))
        back.convert('RGB').save(args.preview)
    print(f'{args.target} : {args.size}x{args.size} px, sujet {covered:.0%} de l\'image de départ')


if __name__ == '__main__':
    sys.exit(main())
