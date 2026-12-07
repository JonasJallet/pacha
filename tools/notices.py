import json
import os
import re
import struct
import subprocess
import sys
from pathlib import Path

LICENCE_FILE = re.compile(r'^(licen[cs]e|copying|notice|unlicense|copyright|ofl|ufl)|licen[cs]e\.(txt|md)$', re.IGNORECASE)
FONT = re.compile(r'\.(ttf|otf)$', re.IGNORECASE)
APACHE = Path('/usr/share/common-licenses/Apache-2.0')
MIT = '''MIT License

Copyright (c) {holders}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
'''


def cargo(native, *arguments):
    program = os.environ.get('CARGO') or str(Path.home() / '.cargo' / 'bin' / 'cargo')
    return subprocess.run([program, *arguments, '--locked', '--offline'], cwd=native, check=True,
                          capture_output=True, text=True).stdout


def built_in(native):
    listing = cargo(native, 'tree', '-p', 'pacha', '-e', 'normal,no-proc-macro', '--prefix', 'none', '--format', '{p}')
    crates = set()
    for line in listing.splitlines():
        parts = line.split()
        if len(parts) >= 2 and not (len(parts) > 2 and parts[2].startswith('(/')):
            crates.add((parts[0], parts[1].removeprefix('v')))
    packages = json.loads(cargo(native, 'metadata', '--format-version', '1'))['packages']
    known = {(package['name'], package['version']): package for package in packages}
    return [known[crate] for crate in sorted(crates) if known[crate]['source']]


def read(path):
    return path.read_text(encoding='utf-8', errors='replace').strip('\n') + '\n'


def licence_files(folder):
    found = sorted(path for path in folder.iterdir() if path.is_file() and LICENCE_FILE.search(path.name))
    inner = sorted(path for sub in folder.iterdir() if sub.is_dir() for path in sub.iterdir()
                   if path.is_file() and LICENCE_FILE.search(path.name))
    return found, inner


def fallback(package):
    expression = package['license'] or ''
    if 'Apache-2.0' in expression and APACHE.exists():
        return 'Apache-2.0 (the crate ships no licence file)', read(APACHE)
    if 'MIT' in expression:
        holders = ', '.join(re.sub(r'\s*<[^>]*>', '', author) for author in package['authors']) or f'the {package["name"]} authors'
        return 'MIT (the crate ships no licence file)', MIT.format(holders=holders)
    raise SystemExit(f'No licence text for {package["name"]} {package["version"]} ({expression}).')


def font_notice(path):
    data = path.read_bytes()
    count = struct.unpack('>H', data[4:6])[0]
    tables = {}
    for index in range(count):
        tag, _, offset, length = struct.unpack('>4sIII', data[12 + 16 * index:28 + 16 * index])
        tables[tag] = offset
    if b'name' not in tables:
        return []
    offset = tables[b'name']
    _, records, strings = struct.unpack('>HHH', data[offset:offset + 6])
    found = {}
    for index in range(records):
        platform, _, _, name, size, start = struct.unpack('>HHHHHH', data[offset + 6 + 12 * index:offset + 18 + 12 * index])
        raw = data[offset + strings + start:offset + strings + start + size]
        if name in (0, 13, 14) and name not in found:
            found[name] = raw.decode('utf-16-be' if platform in (0, 3) else 'latin-1', errors='replace')
    notice = [' '.join(found[name].split()) for name in (0, 13, 14) if name in found]
    return [part if len(part) <= 300 else part[:300].rsplit(' ', 1)[0] + ' (…)' for part in notice]


def main():
    root = Path(sys.argv[1])
    extra = root / 'data' / 'licenses'
    texts = {}
    order = []
    listing = []
    fonts = []

    def keep(text, holder):
        key = ' '.join(text.split())
        if key not in texts:
            texts[key] = (text, [])
            order.append(key)
        if holder not in texts[key][1]:
            texts[key][1].append(holder)

    for package in built_in(root / 'native'):
        name = f'{package["name"]} {package["version"]}'
        folder = Path(package['manifest_path']).parent
        found, inner = licence_files(folder)
        listing.append(f'{name}: {package["license"]}')
        if not found:
            label, text = fallback(package)
            listing[-1] += f', text given: {label}'
            keep(text, name)
        for path in found + inner:
            keep(read(path), f'{name} ({path.relative_to(folder)})')
        for path in sorted(folder.rglob('*')):
            if path.is_file() and FONT.search(path.name):
                where = f'{path.name} in {name}'
                notice = font_notice(path)
                fonts.append(f'{where}: ' + (' / '.join(notice) if notice else 'no notice inside the font, covered by the licences of its crate'))
                if (extra / f'{path.name}.md').exists():
                    keep(read(extra / f'{path.name}.md'), where)

    out = ['What the program carries from other projects', '=' * 44, '',
           'The program is built with the Rust crates below, compiled into it. QuickJS comes inside rquickjs-sys,',
           'the fonts egui draws with inside epaint_default_fonts. Each crate is listed with its licence, then',
           'every licence text follows once, with what it covers.', '']
    out += listing
    out += ['', 'Fonts inside the program', '-' * 24, '']
    out += fonts or ['none']
    out += ['', 'Licence texts', '-' * 13]
    for number, key in enumerate(order, 1):
        text, holders = texts[key]
        out += ['', f'--- {number} of {len(order)}, for: ' + '; '.join(holders), '', text.rstrip('\n')]
    sys.stdout.write('\n'.join(out) + '\n')


main()
