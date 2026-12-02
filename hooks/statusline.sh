#!/bin/bash
# chat-meme — enveloppe de la barre d'état de Claude Code.
#
# Claude Code passe à la commande de barre d'état un JSON : remplissage du
# contexte, quota, nom de la session. Ce script en garde une copie pour le chat,
# puis lance la commande d'origine avec le même JSON : la barre ne change pas.
#
# La commande d'origine est gardée par install.sh dans
# ~/.config/chat-meme/statusline-original ; uninstall.sh la remet en place.
IFS= read -r -N 131072 json 2>/dev/null

dir="${XDG_RUNTIME_DIR:-/run/user/$UID}/chat-meme/status"
session='"session_id"[[:space:]]*:[[:space:]]*"([0-9a-fA-F-]{8,64})"'
if [[ -d $dir && $json =~ $session ]]; then
    printf '%s' "$json" > "$dir/${BASH_REMATCH[1]}.json" 2>/dev/null
fi

original="${XDG_CONFIG_HOME:-$HOME/.config}/chat-meme/statusline-original"
[[ -r $original ]] || exit 0
eval "$(<"$original")" <<<"$json"
