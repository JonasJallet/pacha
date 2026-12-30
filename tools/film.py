#!/usr/bin/env python3
import argparse
import json
import os
import sys

from PIL import Image

USAGE = '''Turn a film of the program into an animated GIF. To film it, keeping the working folder:
  PACHA_TEST_KEEP=1 tools/cargo-capped.sh test -p pacha --test desktop -- --ignored --exact showreel
The folder (out/, in the working folder) holds frames.json and one PNG per frame, the target is the GIF to write.'''

REGION = (440, 300, 1280, 720)


def main():
    parser = argparse.ArgumentParser(description=USAGE, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('folder')
    parser.add_argument('target')
    parser.add_argument('--width', type=int, default=640, help='width of the animated image (default: 640)')
    args = parser.parse_args()

    with open(os.path.join(args.folder, 'frames.json'), encoding='utf-8') as source:
        frames = json.load(source)
    if len(frames) < 2:
        raise SystemExit('Not enough frames.')

    height = round(args.width * (REGION[3] - REGION[1]) / (REGION[2] - REGION[0]))
    images = []
    for frame in frames:
        image = Image.open(os.path.join(args.folder, frame['name'] + '.png')).convert('RGB')
        images.append(image.crop(REGION).resize((args.width, height), Image.LANCZOS))

    sample = images[::max(1, len(images) // 16)][:16]
    sheet = Image.new('RGB', (args.width, height * len(sample)))
    for index, image in enumerate(sample):
        sheet.paste(image, (0, index * height))
    palette = sheet.quantize(colors=255, method=Image.Quantize.MEDIANCUT)
    paletted = [image.quantize(palette=palette, dither=Image.Dither.NONE) for image in images]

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
    print(f"{args.target}: {len(kept)} frames kept out of {len(frames)}, {seconds:.1f} s, {os.path.getsize(args.target) // 1024} KB")


if __name__ == '__main__':
    sys.exit(main())
