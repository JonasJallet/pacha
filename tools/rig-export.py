#!/usr/bin/env python3
"""Découpe un dessin du chat (maitre.svg) en pièces pour le pantin.

Chaque groupe de premier niveau <g id="NOM"> devient NOM.png, recadré au plus
près ; sa place dans le dessin est notée dans pieces.json. Le rendu passe par
gjs (GdkPixbuf), présent sur tout bureau GNOME : aucune dépendance de plus.

Usage : python3 tools/rig-export.py maitre.svg DOSSIER_DE_SORTIE
"""
import copy
import json
import os
import subprocess
import sys
import xml.etree.ElementTree as ET

from PIL import Image

SVG = 'http://www.w3.org/2000/svg'
ET.register_namespace('', SVG)
ET.register_namespace('xlink', 'http://www.w3.org/1999/xlink')


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    master, target = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
    here = os.path.dirname(os.path.abspath(__file__))
    os.makedirs(target, exist_ok=True)
    tree = ET.parse(master)
    root = tree.getroot()
    box = [float(value) for value in root.get('viewBox', '0 0 400 400').split()]
    width, height = round(box[2]), round(box[3])
    groups = [child for child in root if child.tag == f'{{{SVG}}}g' and child.get('id')]
    shared = [child for child in root if child not in groups]
    pieces = {}
    for group in groups:
        name = group.get('id')
        single = ET.Element(root.tag, root.attrib)
        for child in shared:
            single.append(copy.deepcopy(child))
        visible = copy.deepcopy(group)
        # Une pièce cachée dans le dessin maître (paupières) est rendue visible ici.
        for key in ('opacity', 'display', 'visibility'):
            visible.attrib.pop(key, None)
        style = ';'.join(part for part in visible.get('style', '').split(';')
                         if part.split(':')[0].strip() not in ('opacity', 'display', 'visibility'))
        if style:
            visible.set('style', style)
        else:
            visible.attrib.pop('style', None)
        single.append(visible)
        # Le fichier provisoire reste à côté du maître : les images liées sont retrouvées.
        temporary = os.path.join(os.path.dirname(master), f'.piece-{name}.svg')
        rendered = os.path.join(target, f'.piece-{name}.png')
        ET.ElementTree(single).write(temporary, encoding='utf-8', xml_declaration=True)
        try:
            subprocess.run(['gjs', '-m', os.path.join(here, 'svg2png.js'), temporary, rendered, str(width)],
                           check=True, capture_output=True)
            image = Image.open(rendered).convert('RGBA')
        finally:
            os.remove(temporary)
        bounds = image.getchannel('A').point(lambda value: 255 if value > 4 else 0).getbbox()
        os.remove(rendered)
        if bounds is None:
            print(f'  {name} : vide, ignorée')
            continue
        image.crop(bounds).save(os.path.join(target, f'{name}.png'), optimize=True)
        pieces[name] = [bounds[0], bounds[1], bounds[2] - bounds[0], bounds[3] - bounds[1]]
        print(f'  {name} : {pieces[name]}')
    with open(os.path.join(target, 'pieces.json'), 'w', encoding='utf-8') as output:
        json.dump({'canvas': [width, height], 'pieces': pieces}, output, indent=1)
    print(f'{len(pieces)} pièces dans {target}')


if __name__ == '__main__':
    main()
