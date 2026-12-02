#!/bin/bash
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
