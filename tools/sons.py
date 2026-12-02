#!/usr/bin/env python3
"""Les sons du chat, découpés dans de vrais enregistrements de chats en domaine public
(CC0 ou domaine public : voir data/sons/SOURCES.md).

    python3 -I tools/sons.py depuis DOSSIER
                                     écrit data/sons/*.wav depuis les fichiers d'origine
                                     rangés dans DOSSIER, sous leur nom de SOURCES.md
    python3 -I tools/sons.py verifie contrôle format, durées, crêtes, fondus et taille
    python3 -I tools/sons.py ecoute SORTIE.wav
                                     tous les sons à la suite, pour les écouter d'une traite

Format : PCM 16 bits, mono, 22 050 Hz. La conversion passe par GStreamer (gst-launch-1.0),
la découpe par la bibliothèque standard.
"""
import math
import os
import struct
import subprocess
import sys
import tempfile
import wave

HERE = os.path.dirname(os.path.abspath(__file__))
FOLDER = os.path.join(os.path.dirname(HERE), 'data', 'sons')
RATE = 22050
PEAK = 10 ** (-3 / 20)          # crête visée : -3 dBFS
CEILING = 10 ** (-1 / 20)       # crête permise : -1 dBFS
TOTAL_MAX = 300 * 1024

# Les enregistrements d'origine : court nom → nom du fichier téléchargé.
SOURCES = {
    'steffcaffrey': '262312_1844073-hq.mp3',
    'tuberatanka': '110011_1537422-hq.mp3',
    'mafon2': '436541_1196472-hq.mp3',
    'siamois': 'Meow_of_a_Siamese_cat_-_freemaster2.wav',
    'whiskers': "Whiskers'_purr_edit.ogg",
}

# Chaque son : des morceaux (source, début, fin, en secondes) ou des silences (durée),
# puis ses fondus d'entrée et de sortie.
RECIPES = {
    'miaou': {'parts': [('steffcaffrey', 0.00, 0.56)], 'fade': (0.02, 0.04)},
    'miaouLong': {'parts': [('tuberatanka', 0.15, 1.22)], 'fade': (0.03, 0.05)},
    'miaouDouble': {'parts': [('steffcaffrey', 0.00, 0.56), 0.14, ('mafon2', 0.03, 0.52)],
                    'fade': (0.02, 0.04)},
    'miaouTriste': {'parts': [('siamois', 0.18, 1.08)], 'fade': (0.03, 0.05)},
    'mrrp': {'parts': [('mafon2', 0.03, 0.38)], 'fade': (0.02, 0.08)},
    # Une respiration entière : l'expiration forte, puis l'inspiration douce.
    'ronron': {'parts': [('whiskers', 5.75, 7.55)], 'fade': (0.05, 0.08)},
}


def length(recipe):
    return sum(part if isinstance(part, float) else part[2] - part[1] for part in recipe['parts'])


def silence(seconds):
    return [0.0] * int(seconds * RATE)


def write(path, samples):
    with wave.open(path, 'wb') as output:
        output.setnchannels(1)
        output.setsampwidth(2)
        output.setframerate(RATE)
        output.writeframes(b''.join(struct.pack('<h', round(value * 32767)) for value in samples))


def read(path):
    with wave.open(path, 'rb') as source:
        form = (source.getnchannels(), source.getsampwidth(), source.getframerate())
        frames = source.readframes(source.getnframes())
    values = [value / 32767 for (value,) in struct.iter_unpack('<h', frames)]
    return form, values


def convert(source, target):
    """N'importe quel fichier son → WAV mono 16 bits à RATE Hz, par GStreamer."""
    subprocess.run(['gst-launch-1.0', '-q', 'filesrc', f'location={source}', '!', 'decodebin', '!',
                    'audioconvert', '!', 'audioresample', '!',
                    f'audio/x-raw,rate={RATE},channels=1,format=S16LE', '!', 'wavenc', '!',
                    'filesink', f'location={target}'], check=True)


def finish(samples, fade):
    """Crête à -3 dBFS, fondus d'entrée et de sortie (en secondes)."""
    top = max(abs(value) for value in samples) or 1.0
    inward, outward = (max(1, int(seconds * RATE)) for seconds in fade)
    last = len(samples) - 1
    return [value / top * PEAK * max(0.0, min(1.0, n / inward, (last - n) / outward))
            for n, value in enumerate(samples)]


def cook(recipe, takes):
    samples = []
    for part in recipe['parts']:
        if isinstance(part, float):
            samples += silence(part)
            continue
        name, start, end = part
        piece = takes[name][int(start * RATE):int(end * RATE)]
        samples += finish(piece, recipe['fade'])     # chaque morceau garde ses propres fondus
    return finish(samples, recipe['fade'])


def build(folder):
    with tempfile.TemporaryDirectory() as work:
        takes = {}
        for name, file in SOURCES.items():
            target = os.path.join(work, f'{name}.wav')
            convert(os.path.join(folder, file), target)
            _, takes[name] = read(target)
    os.makedirs(FOLDER, exist_ok=True)
    for name, recipe in RECIPES.items():
        write(os.path.join(FOLDER, f'{name}.wav'), cook(recipe, takes))
    print(f'{len(RECIPES)} sons écrits dans {FOLDER}')


def verify():
    problems, total = [], 0
    for name, recipe in RECIPES.items():
        expected = length(recipe)
        path = os.path.join(FOLDER, f'{name}.wav')
        if not os.path.exists(path):
            problems.append(f'{name} : absent')
            continue
        total += os.path.getsize(path)
        form, values = read(path)
        if form != (1, 2, RATE):
            problems.append(f'{name} : format {form}, attendu mono 16 bits {RATE} Hz')
            continue
        seconds = len(values) / RATE
        if abs(seconds - expected) > 0.02:
            problems.append(f'{name} : {seconds:.2f} s, attendu {expected:.2f} s')
        top = max(abs(value) for value in values)
        if top > CEILING:
            problems.append(f'{name} : crête à {20 * math.log10(top):.1f} dBFS')
        edge = int(0.005 * RATE)
        if max(abs(value) for value in values[:edge] + values[-edge:]) > 0.25 * top:
            problems.append(f'{name} : pas de fondu au début ou à la fin')
    if total > TOTAL_MAX:
        problems.append(f'taille totale {total // 1024} Ko, au plus {TOTAL_MAX // 1024} Ko')
    for problem in problems:
        print(problem)
    good = len(RECIPES) - len({problem.split(' :')[0] for problem in problems if ' :' in problem})
    print(f'{good}/{len(RECIPES)} sons conformes ({total // 1024} Ko)')
    return 0 if not problems else 1


def main():
    command = sys.argv[1] if len(sys.argv) > 1 else ''
    if command == 'depuis' and len(sys.argv) == 3:
        build(sys.argv[2])
    elif command == 'verifie':
        sys.exit(verify())
    elif command == 'ecoute' and len(sys.argv) == 3:
        chain = []
        for name in RECIPES:
            _, values = read(os.path.join(FOLDER, f'{name}.wav'))
            repeat = 3 if name == 'ronron' else 1
            chain += values * repeat + silence(0.6)
        write(sys.argv[2], chain)
        print(f'{sys.argv[2]} : {", ".join(RECIPES)} (ronron trois respirations)')
    else:
        raise SystemExit(__doc__)


if __name__ == '__main__':
    main()
