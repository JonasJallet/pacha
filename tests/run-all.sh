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
step "Core under gjs" gjs -m "$root/tests/core/run.js"
if command -v node >/dev/null; then
    step "Core under node" node "$root/tests/core/run.js"
else
    echo
    echo "══ Core under node: node is missing, series skipped"
fi
if [[ ! -x ${CARGO:-$HOME/.cargo/bin/cargo} ]]; then
    echo
    echo "══ Program: cargo is missing, series skipped"
    exit $(( failed > 0 ))
fi
step "Workspace: program, Rust core and its oracle against the JavaScript core" "$root/tools/cargo-capped.sh" test
step "Program: build" "$root/tools/cargo-capped.sh" build -p pacha
step "Program: commands (fake home folder)" "$root/tests/native/test.sh"
step ".deb package (unpacked, not installed)" "$root/tests/package/test.sh"
if [[ ${1:-} != --no-shell ]]; then
    step "Test Shell: the program" env PACHA_TEST_TIMEOUT=120 \
        "$root/tests/shell/run.sh" "$root/tests/shell/native.js" --x11=pacha
    step "Test Shell: the settings" env PACHA_TEST_TIMEOUT=120 \
        "$root/tests/shell/run.sh" "$root/tests/shell/native-settings.js" --x11=pacha
    step "Test Shell: the laser game" env PACHA_TEST_TIMEOUT=150 \
        "$root/tests/shell/run.sh" "$root/tests/shell/native-game.js" --x11=pacha
    step "Test Shell: clicks (whole board, immediate laser)" env PACHA_TEST_TIMEOUT=150 \
        "$root/tests/shell/run.sh" "$root/tests/shell/native-clicks.js" --x11=pacha --screens=1920x1200
    step "Test Shell: hooking up to Claude Code" env PACHA_TEST_TIMEOUT=120 \
        "$root/tests/shell/run.sh" "$root/tests/shell/native-hookup.js" --x11=pacha
    step "Test Shell: answering from the bubble" env PACHA_TEST_TIMEOUT=150 \
        "$root/tests/shell/run.sh" "$root/tests/shell/native-decide.js" --x11=pacha
    step "Test Shell: a session's nickname" env PACHA_TEST_TIMEOUT=200 \
        "$root/tests/shell/run.sh" "$root/tests/shell/native-rename.js" --x11=pacha --x11=Gjs
    step "Two-screen test Shell: the bench" env PACHA_TEST_TIMEOUT=60 \
        "$root/tests/shell/run.sh" "$root/tests/shell/bench-screens.js" --screens=1280x720,1024x768
    step "Two-screen test Shell: home, laser and carry" env PACHA_TEST_TIMEOUT=240 \
        "$root/tests/shell/run.sh" "$root/tests/shell/native-screens.js" --x11=pacha --screens=1280x720,1024x768
    step "Two-screen test Shell: grab, drop, laser and yarn filmed, no duplicate" "$root/tests/shell/carry-filmed.sh"
    step "Two-screen test Shell: a screen turned off, then given back" env PACHA_TEST_TIMEOUT=120 \
        "$root/tests/shell/run.sh" "$root/tests/shell/native-screen-removed.js" --x11=pacha --screens=1280x720,1024x768
fi
echo
if (( failed > 0 )); then
    echo "$failed series failed."
    exit 1
fi
echo "All series pass."
