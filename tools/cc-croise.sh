#!/bin/bash
# Compilateur C de circonstance pour tools/verifie-cibles.sh.
#
# « cargo check --target … » ne lie rien : le code C des dépendances (QuickJS) n'a qu'à
# se compiler, peu importe pour quelle machine. On le confie donc au gcc d'ici, après
# avoir retiré les options propres aux compilateurs d'Apple, qu'il ne connaît pas.
kept=()
skip=0
for argument in "$@"; do
    if (( skip )); then
        skip=0
        continue
    fi
    case "$argument" in
        -arch | -isysroot) skip=1 ;;
        -mmacosx-version-min=* | --target=*) ;;
        *) kept+=("$argument") ;;
    esac
done
exec gcc "${kept[@]}"
