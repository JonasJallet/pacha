#!/bin/bash
IFS= read -r -N 131072 json 2>/dev/null

dir="${XDG_RUNTIME_DIR:-/run/user/$UID}/chat-meme/status"
session='"session_id"[[:space:]]*:[[:space:]]*"([0-9a-fA-F-]{8,64})"'
if [[ -d $dir && $json =~ $session ]]; then
    printf '%s' "$json" > "$dir/${BASH_REMATCH[1]}.json" 2>/dev/null
fi

original="${XDG_CONFIG_HOME:-$HOME/.config}/chat-meme/statusline-original"
[[ -r $original ]] || exit 0
eval "$(<"$original")" <<<"$json"
