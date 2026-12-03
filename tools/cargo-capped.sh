#!/bin/bash
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
cargo="${CARGO:-$HOME/.cargo/bin/cargo}"
limit="${PACHA_MEMORY:-3G}"
jobs="${PACHA_JOBS:-4}"
lock="${XDG_RUNTIME_DIR:-/tmp}/pacha-cargo.lock"

exec 9>"$lock"
if ! flock -n 9; then
    echo "A build is already running: one at a time." >&2
    exit 75
fi
cd "$here/native" || exit 1
start=$(date +%s.%N)
systemd-run --user --scope --quiet --collect -p MemoryMax="$limit" -p MemorySwapMax=0 \
    bash -c 'export CARGO_BUILD_JOBS="$1"; shift; "$@"; code=$?
             group=$(cut -d: -f3 /proc/self/cgroup)
             peak=$(cat "/sys/fs/cgroup$group/memory.peak" 2>/dev/null || echo 0)
             echo "── peak memory: $((peak / 1048576)) MiB" >&2
             exit $code' _ "$jobs" "$cargo" "$@"
code=$?
end=$(date +%s.%N)
LC_ALL=C printf '── time: %.1f s · exit code: %d\n' "$(echo "$end - $start" | bc)" "$code" >&2
exit $code
