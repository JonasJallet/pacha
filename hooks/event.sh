#!/bin/bash
exec >/dev/null 2>&1

dir="${XDG_RUNTIME_DIR:-/run/user/$UID}/chat-meme/events"
[[ -d $dir && -w $dir ]] || exit 0

pending=("$dir"/*.json)
if (( ${#pending[@]} >= 300 )); then
    : > "$dir/../overflow"
    exit 0
fi

IFS= read -r -N 250000 payload
[[ -n $payload ]] || exit 0
printf '%s' "$payload" > "$dir/$$.json"
exit 0
