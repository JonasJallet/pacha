#!/bin/bash
set -u
root=$(cd "$(dirname "$0")/.." && pwd)
failed=0
step() {
    echo
    echo "══ $1"
    shift
    "$@" || failed=$((failed + 1))
}
if [[ ! -x ${CARGO:-$HOME/.cargo/bin/cargo} ]]; then
    echo
    echo "══ cargo is missing, nothing can run"
    exit 1
fi
step "Workspace: program and Rust core" "$root/tools/cargo-capped.sh" test
step "Program: build" "$root/tools/cargo-capped.sh" build -p pacha
step "Program: commands (fake home folder)" "$root/tests/native/test.sh"
step ".deb package (unpacked, not installed)" "$root/tests/package/test.sh"
step "apt repository (temporary folder, throwaway keys)" "$root/tests/apt/test.sh"
if [[ ${1:-} != --no-shell ]]; then
    step "Test Shell: the program on a desktop, scene by scene" "$root/tools/cargo-capped.sh" test -p pacha --test desktop -- \
        --ignored --test-threads=1 --skip cost --skip showreel --skip pictures
fi
echo
if (( failed > 0 )); then
    echo "$failed series failed."
    exit 1
fi
echo "All series pass."
