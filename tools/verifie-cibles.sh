#!/bin/bash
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
