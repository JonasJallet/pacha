#!/bin/bash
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
