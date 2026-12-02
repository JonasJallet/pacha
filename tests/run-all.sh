#!/bin/bash
# Lance tous les essais, du plus léger au plus lourd. Les scénarios du Shell de
# test sont joués un par un : jamais deux GNOME Shell de test à la fois.
# Usage : tests/run-all.sh [--sans-shell]
set -u
root=$(cd "$(dirname "$0")/.." && pwd)
failed=0
step() {
    echo
    echo "══ $1"
    shift
    "$@" || failed=$((failed + 1))
}
# Le noyau partagé (moteur de décision, lecture des formats, chef d'orchestre,
# minuteur) passe les mêmes essais sur chaque moteur JavaScript disponible.
step "Noyau partagé sous gjs (le moteur de GNOME)" gjs -m "$root/tests/core/run.js"
if command -v node >/dev/null; then
    step "Noyau partagé sous node" node "$root/tests/core/run.js"
else
    echo
    echo "══ Noyau partagé sous node : node est absent, série sautée"
fi
step "Scripts lancés par Claude Code" "$root/tests/hooks/test.sh"
step "Installation et désinstallation (faux dossier personnel)" "$root/tests/install/test.sh"
# Le programme natif (Rust) : ses essais compilent ce qu'il faut, sous plafond de
# mémoire, une compilation à la fois (tools/cargo-borne.sh).
native=0
if [[ -x ${CARGO:-$HOME/.cargo/bin/cargo} ]]; then
    native=1
    step "Programme natif : pantin, cerveau embarqué (noyau sous QuickJS), bureau, installateur" "$root/tools/cargo-borne.sh" test
    step "Programme natif : compilation" "$root/tools/cargo-borne.sh" build -p pacha
    step "Programme natif : commandes (faux dossier personnel)" "$root/tests/natif/test.sh"
    step "Paquet .deb (décompressé, pas installé)" "$root/tests/paquet/test.sh"
else
    echo
    echo "══ Programme natif : cargo est absent, séries sautées"
fi
if [[ ${1:-} != --sans-shell ]]; then
    for scenario in smoke features cli lifecycle; do
        step "Shell de test : $scenario" env CHAT_MEME_TEST_TIMEOUT=240 "$root/tests/shell/run.sh" "$root/tests/shell/$scenario.js"
    done
    if (( native )); then
        step "Shell de test : le programme natif" env CHAT_MEME_TEST_TIMEOUT=120 \
            "$root/tests/shell/run.sh" "$root/tests/shell/natif.js" --no-extension --x11=pacha
        step "Shell de test : le programme natif, ses réglages" env CHAT_MEME_TEST_TIMEOUT=120 \
            "$root/tests/shell/run.sh" "$root/tests/shell/natif-reglages.js" --no-extension --x11=pacha
        step "Shell de test : le programme natif, le jeu du laser" env CHAT_MEME_TEST_TIMEOUT=150 \
            "$root/tests/shell/run.sh" "$root/tests/shell/natif-jeu.js" --no-extension --x11=pacha
        step "Shell de test : le programme natif, son branchement sur Claude Code" env CHAT_MEME_TEST_TIMEOUT=120 \
            "$root/tests/shell/run.sh" "$root/tests/shell/natif-branchement.js" --no-extension --x11=pacha
        step "Shell de test à deux écrans : le banc" env CHAT_MEME_TEST_TIMEOUT=60 \
            "$root/tests/shell/run.sh" "$root/tests/shell/banc-ecrans.js" --no-extension --screens=1280x720,1024x768
        step "Shell de test à deux écrans : place, laser et transport" env CHAT_MEME_TEST_TIMEOUT=240 \
            "$root/tests/shell/run.sh" "$root/tests/shell/natif-ecrans.js" --no-extension --x11=pacha --screens=1280x720,1024x768
        step "Shell de test à deux écrans : prise, pose et laser filmés, sans doublon" "$root/tests/shell/prise-filmee.sh"
        step "Shell de test à deux écrans : un écran désactivé, puis rendu" env CHAT_MEME_TEST_TIMEOUT=120 \
            "$root/tests/shell/run.sh" "$root/tests/shell/natif-ecran-retire.js" --no-extension --x11=pacha --screens=1280x720,1024x768
    fi
fi
echo
if (( failed > 0 )); then
    echo "$failed série(s) en échec."
    exit 1
fi
echo "Toutes les séries passent."
