#!/bin/bash
# Lance cargo dans le dossier natif/ avec un plafond de mémoire, et dit ce que ça a coûté.
#   tools/cargo-borne.sh build -p pacha-lib
#   tools/cargo-borne.sh test
# Le plafond (3 Gio par défaut, CHAT_MEME_MEMOIRE pour le changer) s'applique à cargo et
# à tout ce qu'il lance : au-delà, la compilation est arrêtée, le reste de la machine
# n'en souffre pas. Une seule compilation à la fois : un verrou refuse la seconde.
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
cargo="${CARGO:-$HOME/.cargo/bin/cargo}"
limit="${CHAT_MEME_MEMOIRE:-3G}"
jobs="${CHAT_MEME_TACHES:-4}"
lock="${XDG_RUNTIME_DIR:-/tmp}/chat-meme-cargo.lock"

exec 9>"$lock"
if ! flock -n 9; then
    echo "Une compilation est déjà en cours : une seule à la fois." >&2
    exit 75
fi
cd "$here/natif" || exit 1
start=$(date +%s.%N)
systemd-run --user --scope --quiet --collect -p MemoryMax="$limit" -p MemorySwapMax=0 \
    bash -c 'export CARGO_BUILD_JOBS="$1"; shift; "$@"; code=$?
             group=$(cut -d: -f3 /proc/self/cgroup)
             peak=$(cat "/sys/fs/cgroup$group/memory.peak" 2>/dev/null || echo 0)
             echo "── mémoire maximale : $((peak / 1048576)) Mio" >&2
             exit $code' _ "$jobs" "$cargo" "$@"
code=$?
end=$(date +%s.%N)
LC_ALL=C printf '── durée : %.1f s · code de sortie : %d\n' "$(echo "$end - $start" | bc)" "$code" >&2
exit $code
