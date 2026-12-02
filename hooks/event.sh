#!/bin/bash
# chat-meme — dépose un événement de session Claude Code dans le dossier du chat.
#
# Claude Code lance ce script à chaque événement choisi (voir install.sh) et lui
# passe l'événement en JSON sur l'entrée standard. Contrat :
#   - aucune sortie et code de retour toujours 0 : une session ne doit jamais en souffrir ;
#   - aucun autre programme lancé : uniquement des commandes internes de bash ;
#   - si le chat ne tourne pas (dossier absent), ne rien faire.
# L'extension lit le fichier, puis le supprime.
exec >/dev/null 2>&1

dir="${XDG_RUNTIME_DIR:-/run/user/$UID}/chat-meme/events"
[[ -d $dir && -w $dir ]] || exit 0

# Plafond : si le chat ne lit plus (écran verrouillé longtemps), on arrête d'empiler.
pending=("$dir"/*.json)
if (( ${#pending[@]} >= 300 )); then
    : > "$dir/../overflow"
    exit 0
fi

# Lecture bornée. Le plafond est large : la fin d'un long message compte (c'est là
# qu'est la question posée). Au-delà, l'événement est coupé et l'extension en
# récupère le début.
IFS= read -r -N 250000 payload
[[ -n $payload ]] || exit 0
printf '%s' "$payload" > "$dir/$$.json"
exit 0
