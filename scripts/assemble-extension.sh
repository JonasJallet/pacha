#!/bin/bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
shared=(core data)

if [[ $# -ne 1 || -z $1 || $1 == -* ]]; then
    sed -n '2,/^[^#]/{/^#/p}' "$0" | sed 's/^# \{0,1\}//'
    exit 2
fi
target=$(realpath -m -- "$1")

case "$root/" in
    "$target/"*) echo "Refusé : $target contient le projet lui-même." >&2; exit 1 ;;
esac
if [[ $target == / || $target == "$HOME" ]]; then
    echo "Refusé : $target n'est pas un dossier d'extension." >&2
    exit 1
fi
if [[ -e $target && ! -d $target ]]; then
    echo "Refusé : $target existe et n'est pas un dossier." >&2
    exit 1
fi
if [[ -d $target && -n $(ls -A "$target") && ! -f $target/metadata.json ]]; then
    echo "Refusé : $target n'est pas vide et ne ressemble pas à une extension (pas de metadata.json)." >&2
    exit 1
fi

staging="$target.assemblage.$$"
trap 'rm -rf "$staging"' EXIT
rm -rf "$staging"
mkdir -p "$staging"
cp -r "$root/extension/." "$staging/"
for folder in "${shared[@]}"; do
    cp -r "$root/$folder" "$staging/$folder"
done
rm -rf "$target"
mv "$staging" "$target"
echo "Extension assemblée dans $target"
