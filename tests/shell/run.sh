#!/bin/bash
# Joue un scénario dans un GNOME Shell de test : sans écran, à part de la session
# en cours (bus, réglages, dossier personnel et dossier d'exécution séparés),
# plafonné en mémoire et en durée. Rien n'est écrit hors du dossier de travail.
#
# Usage : tests/shell/run.sh SCENARIO.js [--no-extension] [--ubuntu] [--x11=CLASSE]…
#   --no-extension  ne charge pas le chat (pour vérifier le banc d'essai seul)
#   --ubuntu        mode de session Ubuntu (dock, icônes de bureau), plus lourd
#   --x11=CLASSE    le scénario lance un programme X11 de cette classe (WM_CLASS).
#                   L'outil de test du Shell fait ignorer à mutter toute fenêtre X11
#                   qui n'est pas de ses propres programmes : sans cette option, elle
#                   n'est jamais affichée.
#   --screens=LxH,LxH…
#                   plusieurs écrans virtuels (avec --no-extension seulement). L'outil
#                   de test n'en monte qu'un : le Shell est alors lancé ici même, comme
#                   l'outil le fait (mêmes dossiers, réglages, fond et filtre de fenêtres).
#
# Le Shell de test et le chat y parlent français (LANG=fr_FR.UTF-8, et PACHA_LANGUE=fr : sans
# elle, le chat démarre en anglais), quelle que soit la machine : les scénarios cliquent sur
# des libellés français.
#
# Variables : CHAT_MEME_TEST_TIMEOUT (secondes, défaut 90), CHAT_MEME_TEST_KEEP=1
# pour garder le dossier de travail, TMPDIR pour choisir où il est créé,
# CHAT_MEME_TEST_EXTENSION pour essayer une extension déjà assemblée (par défaut,
# elle est assemblée ici par scripts/assemble-extension.sh, comme le fait install.sh).
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)

scenario=""
with_extension=1
x11_args=()
classes=()
screens=()
mode=""
for arg in "$@"; do
    case "$arg" in
        --no-extension) with_extension=0 ;;
        --ubuntu) mode="ubuntu" ;;
        --x11=*) x11_args+=(--extra-filter "${arg#--x11=}"); classes+=("${arg#--x11=}") ;;
        --screens=*) IFS=, read -r -a screens <<< "${arg#--screens=}" ;;
        *) scenario=$(realpath "$arg") ;;
    esac
done
[[ -f "$scenario" ]] || { echo "Scénario introuvable." >&2; exit 2; }

work=$(mktemp -d "${TMPDIR:-/tmp}/chat-meme-test.XXXXXX")
mkdir -p "$work/home/.claude/sessions" "$work/out"
# Le dossier d'exécution porte des sockets : son chemin doit rester court.
run_dir=$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/cmt.XXXXXX")
chmod 700 "$run_dir"

extension_args=()
if (( with_extension )); then
    assembled="${CHAT_MEME_TEST_EXTENSION:-}"
    if [[ -z $assembled ]]; then
        assembled="$work/extension"
        "$root/scripts/assemble-extension.sh" "$assembled" > /dev/null || { echo "Assemblage de l'extension impossible." >&2; exit 2; }
    fi
    # Paquet de l'extension : une simple archive, sans compilation.
    python3 -I - "$assembled" "$work/chat-meme.zip" <<'EOF' || exit 2
import os, sys, zipfile
source, target = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(target, 'w', zipfile.ZIP_DEFLATED) as archive:
    for folder, _, files in os.walk(source):
        for name in files:
            path = os.path.join(folder, name)
            archive.write(path, os.path.relpath(path, source))
EOF
    extension_args=(--extension "$work/chat-meme.zip")
fi

# Le lanceur : l'outil de test du Shell, ou, pour plusieurs écrans, le Shell lui-même.
launcher=(gnome-shell-test-tool --headless "${x11_args[@]}" "${extension_args[@]}" "$scenario")
if (( ${#screens[@]} > 0 )); then
    (( with_extension )) && { echo "--screens va avec --no-extension." >&2; exit 2; }
    xdg="$work/xdg"
    mkdir -p "$xdg/config/glib-2.0/settings"
    : > "$xdg/config/glib-2.0/settings/keyfile"
    monitors=()
    for screen in "${screens[@]}"; do
        monitors+=(--virtual-monitor "$screen")
    done
    filter="Gnome-shell-perf-helper"
    for class in "${classes[@]}"; do
        filter+=",$class"
    done
    launcher=(env XDG_CACHE_HOME="$xdg/cache" XDG_CONFIG_HOME="$xdg/config" XDG_DATA_HOME="$xdg/data"
        GSETTINGS_BACKEND=keyfile SHELL_BACKGROUND_IMAGE=/usr/share/gnome-shell/perf-background.xml
        MUTTER_WM_CLASS_FILTER="$filter"
        gnome-shell --automation-script "$scenario" --force-animations --headless "${monitors[@]}"
        --wayland-display gnome-shell-test-display)
fi

unit="chat-meme-test-$$"
mode_args=(-u GNOME_SHELL_SESSION_MODE)
[[ -n "$mode" ]] && mode_args=(GNOME_SHELL_SESSION_MODE="$mode")

systemd-run --user --scope --quiet --unit="$unit" \
    -p MemoryMax=900M -p MemorySwapMax=0 -- \
    env -u WAYLAND_DISPLAY -u DISPLAY -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME -u XDG_STATE_HOME "${mode_args[@]}" \
        -u LC_ALL -u LC_MESSAGES -u LANGUAGE LANG=fr_FR.UTF-8 PACHA_LANGUE=fr \
        HOME="$work/home" XDG_RUNTIME_DIR="$run_dir" XDG_CONFIG_DIRS="$work/xdg-systeme" \
        CHAT_MEME_TEST_OUT="$work/out" CHAT_MEME_TEST_ROOT="$root" \
        PACHA_SOUND_PLAYER="${PACHA_SOUND_PLAYER:-$root/tests/shell/lecteur-factice.sh}" \
    nice -n 10 timeout --kill-after=5 "${CHAT_MEME_TEST_TIMEOUT:-90}" \
    dbus-run-session -- "${launcher[@]}" \
    > "$work/shell.log" 2>&1
status=$?
systemctl --user stop "$unit.scope" 2>/dev/null
systemctl --user reset-failed "$unit.scope" 2>/dev/null
# Un Shell de test arrêté de force laisse des points de montage morts (portail de
# documents, gvfs) dans son dossier d'exécution : on les détache avant de le supprimer.
while read -r mount; do
    fusermount3 -uz "$mount" 2>/dev/null
done < <(awk -v dir="$run_dir/" 'index($5, dir) == 1 {print $5}' /proc/self/mountinfo)
rm -rf "$run_dir"

echo "Code de sortie : $status (0 = scénario réussi, 124 = durée dépassée)"
echo "Dossier de travail : $work"
if [[ -f "$work/out/report.json" ]]; then
    echo "--- rapport"
    cat "$work/out/report.json"; echo
fi
echo "--- erreurs et avertissements du Shell (extrait)"
grep -E "JS ERROR|JS WARNING|CRITICAL|chat-meme|pacha|Script failed|Extension .* error|Unrecognized" "$work/shell.log" | head -40
if [[ "${CHAT_MEME_TEST_KEEP:-0}" != 1 && $status -eq 0 && -z "$(ls -A "$work/out" 2>/dev/null)" ]]; then
    rm -rf "$work"
fi
exit $status
