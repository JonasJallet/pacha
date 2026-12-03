#!/bin/bash
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)

scenario=""
x11_args=()
classes=()
screens=()
mode=""
for arg in "$@"; do
    case "$arg" in
        --ubuntu) mode="ubuntu" ;;
        --x11=*) x11_args+=(--extra-filter "${arg#--x11=}"); classes+=("${arg#--x11=}") ;;
        --screens=*) IFS=, read -r -a screens <<< "${arg#--screens=}" ;;
        *) scenario=$(realpath "$arg") ;;
    esac
done
[[ -f "$scenario" ]] || { echo "Scenario not found." >&2; exit 2; }

work=$(mktemp -d "${TMPDIR:-/tmp}/pacha-test.XXXXXX")
mkdir -p "$work/home/.claude/sessions" "$work/out"
run_dir=$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/pt.XXXXXX")
chmod 700 "$run_dir"

launcher=(gnome-shell-test-tool --headless "${x11_args[@]}" "$scenario")
if (( ${#screens[@]} > 0 )); then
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

unit="pacha-test-$$"
mode_args=(-u GNOME_SHELL_SESSION_MODE)
[[ -n "$mode" ]] && mode_args=(GNOME_SHELL_SESSION_MODE="$mode")

systemd-run --user --scope --quiet --unit="$unit" \
    -p MemoryMax=900M -p MemorySwapMax=0 -- \
    env -u WAYLAND_DISPLAY -u DISPLAY -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME -u XDG_STATE_HOME "${mode_args[@]}" \
        -u LC_ALL -u LC_MESSAGES -u LANGUAGE LANG=fr_FR.UTF-8 PACHA_LANGUAGE=fr \
        HOME="$work/home" XDG_RUNTIME_DIR="$run_dir" XDG_CONFIG_DIRS="$work/xdg-system" \
        PACHA_TEST_OUT="$work/out" PACHA_TEST_ROOT="$root" \
        PACHA_SOUND_PLAYER="${PACHA_SOUND_PLAYER:-$root/tests/shell/fake-player.sh}" \
    nice -n 10 timeout --kill-after=5 "${PACHA_TEST_TIMEOUT:-90}" \
    dbus-run-session -- "${launcher[@]}" \
    > "$work/shell.log" 2>&1
status=$?
systemctl --user stop "$unit.scope" 2>/dev/null
systemctl --user reset-failed "$unit.scope" 2>/dev/null
while read -r mount; do
    fusermount3 -uz "$mount" 2>/dev/null
done < <(awk -v dir="$run_dir/" 'index($5, dir) == 1 {print $5}' /proc/self/mountinfo)
rm -rf "$run_dir"

echo "Exit code: $status (0 = scenario passed, 124 = timed out)"
echo "Work folder: $work"
if [[ -f "$work/out/report.json" ]]; then
    echo "--- report"
    cat "$work/out/report.json"; echo
fi
echo "--- Shell errors and warnings (excerpt)"
grep -E "JS ERROR|JS WARNING|CRITICAL|pacha|Script failed|Unrecognized" "$work/shell.log" | head -40
if [[ "${PACHA_TEST_KEEP:-0}" != 1 && $status -eq 0 && -z "$(ls -A "$work/out" 2>/dev/null)" ]]; then
    rm -rf "$work"
fi
exit $status
