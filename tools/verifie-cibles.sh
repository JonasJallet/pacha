#!/bin/bash
# Vérifie, depuis Linux, que le programme natif passe la vérification de types pour
# Windows et pour macOS (cargo check : rien n'est lié, rien n'est exécuté).
#   tools/verifie-cibles.sh            les deux cibles
#   tools/verifie-cibles.sh windows    une seule (windows ou macos)
#
# Il faut les bibliothèques standard de ces cibles :
#   rustup target add x86_64-pc-windows-gnu aarch64-apple-darwin
# Ce que cela prouve : le code propre à chaque système est écrit correctement.
# Ce que cela ne prouve pas : qu'il se lie, ni qu'il se comporte bien une fois lancé ;
# seule une compilation sur place (.github/workflows/build.yml) puis un essai le diront.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
rustup="${RUSTUP:-$HOME/.cargo/bin/rustup}"
declare -A triples=([windows]=x86_64-pc-windows-gnu [macos]=aarch64-apple-darwin)
failed=0
for name in ${1:-windows macos}; do
    triple=${triples[$name]:-}
    if [[ -z $triple ]]; then
        echo "Cible inconnue : $name (windows ou macos)." >&2
        exit 2
    fi
    if ! "$rustup" target list --installed 2>/dev/null | grep -qx "$triple"; then
        echo "══ $name : cible $triple absente (rustup target add $triple), vérification sautée"
        continue
    fi
    echo "══ $name ($triple)"
    variable=${triple//-/_}
    env "CC_$variable=$here/cc-croise.sh" "AR_$variable=ar" "$here/cargo-borne.sh" check --target "$triple" "${@:2}" \
        2> >(grep -v '^ *\(Compiling\|Checking\|Downloaded\|Downloading\) ' >&2) || failed=$((failed + 1))
done
exit $(( failed > 0 ))
