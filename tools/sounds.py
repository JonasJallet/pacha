#!/usr/bin/env python3
import math
import os
import struct
import subprocess
import sys
import tempfile
import wave

USAGE = '''usage: sounds.py COMMAND ARGUMENTS
  from FOLDER        cut the sounds out of the original recordings in FOLDER (see data/sounds/SOURCES.md)
  check              check format, lengths, peaks, fades and total size
  listen TARGET.wav  all the sounds one after another in one file, the purr three breaths long'''

HERE = os.path.dirname(os.path.abspath(__file__))
FOLDER = os.path.join(os.path.dirname(HERE), 'data', 'sounds')
RATE = 22050
PEAK = 10 ** (-3 / 20)
CEILING = 10 ** (-1 / 20)
TOTAL_MAX = 300 * 1024

SOURCES = {
    'steffcaffrey': '262312_1844073-hq.mp3',
    'tuberatanka': '110011_1537422-hq.mp3',
    'mafon2': '436541_1196472-hq.mp3',
    'siamese': 'Meow_of_a_Siamese_cat_-_freemaster2.wav',
    'whiskers': "Whiskers'_purr_edit.ogg",
}

RECIPES = {
    'meow': {'parts': [('steffcaffrey', 0.00, 0.56)], 'fade': (0.02, 0.04)},
    'meowLong': {'parts': [('tuberatanka', 0.15, 1.22)], 'fade': (0.03, 0.05)},
    'meowDouble': {'parts': [('steffcaffrey', 0.00, 0.56), 0.14, ('mafon2', 0.03, 0.52)],
                    'fade': (0.02, 0.04)},
    'meowSad': {'parts': [('siamese', 0.18, 1.08)], 'fade': (0.03, 0.05)},
    'mrrp': {'parts': [('mafon2', 0.03, 0.38)], 'fade': (0.02, 0.08)},
    'purr': {'parts': [('whiskers', 5.75, 7.55)], 'fade': (0.05, 0.08)},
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
    subprocess.run(['gst-launch-1.0', '-q', 'filesrc', f'location={source}', '!', 'decodebin', '!',
                    'audioconvert', '!', 'audioresample', '!',
                    f'audio/x-raw,rate={RATE},channels=1,format=S16LE', '!', 'wavenc', '!',
                    'filesink', f'location={target}'], check=True)


def finish(samples, fade):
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
        samples += finish(piece, recipe['fade'])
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
    print(f'{len(RECIPES)} sounds written to {FOLDER}')


def verify():
    problems, total = [], 0
    for name, recipe in RECIPES.items():
        expected = length(recipe)
        path = os.path.join(FOLDER, f'{name}.wav')
        if not os.path.exists(path):
            problems.append(f'{name}: missing')
            continue
        total += os.path.getsize(path)
        form, values = read(path)
        if form != (1, 2, RATE):
            problems.append(f'{name}: format {form}, expected mono 16-bit {RATE} Hz')
            continue
        seconds = len(values) / RATE
        if abs(seconds - expected) > 0.02:
            problems.append(f'{name}: {seconds:.2f} s, expected {expected:.2f} s')
        top = max(abs(value) for value in values)
        if top > CEILING:
            problems.append(f'{name}: peak at {20 * math.log10(top):.1f} dBFS')
        edge = int(0.005 * RATE)
        if max(abs(value) for value in values[:edge] + values[-edge:]) > 0.25 * top:
            problems.append(f'{name}: no fade at the start or at the end')
    if total > TOTAL_MAX:
        problems.append(f'total size {total // 1024} KB, at most {TOTAL_MAX // 1024} KB')
    for problem in problems:
        print(problem)
    good = len(RECIPES) - len({problem.split(':')[0] for problem in problems if ':' in problem})
    print(f'{good}/{len(RECIPES)} sounds pass ({total // 1024} KB)')
    return 0 if not problems else 1


def main():
    command = sys.argv[1] if len(sys.argv) > 1 else ''
    if command == 'from' and len(sys.argv) == 3:
        build(sys.argv[2])
    elif command == 'check':
        sys.exit(verify())
    elif command == 'listen' and len(sys.argv) == 3:
        chain = []
        for name in RECIPES:
            _, values = read(os.path.join(FOLDER, f'{name}.wav'))
            repeat = 3 if name == 'purr' else 1
            chain += values * repeat + silence(0.6)
        write(sys.argv[2], chain)
        print(f'{sys.argv[2]}: {", ".join(RECIPES)} (purr three breaths long)')
    else:
        raise SystemExit(USAGE)


if __name__ == '__main__':
    main()
