#!/bin/bash
# Vérifie les deux scripts que Claude Code lance : le dépôt des événements de
# session (hooks/event.sh) et l'enveloppe de la barre d'état (hooks/statusline.sh).
# Tout se passe dans un dossier temporaire ; rien n'est lu ni écrit ailleurs.
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
event="$root/hooks/event.sh"
bar="$root/hooks/statusline.sh"

work=$(mktemp -d "${TMPDIR:-/tmp}/chat-meme-hooks.XXXXXX")
trap 'rm -rf "$work"' EXIT
export XDG_RUNTIME_DIR="$work/run" XDG_CONFIG_HOME="$work/config" HOME="$work/home"
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME" "$HOME"
events="$XDG_RUNTIME_DIR/chat-meme/events"
status="$XDG_RUNTIME_DIR/chat-meme/status"

total=0
failed=0
check() {
    total=$((total + 1))
    if ! eval "$2"; then
        failed=$((failed + 1))
        echo "ÉCHEC  $1"
    fi
}
count() { find "$1" -maxdepth 1 -name '*.json' 2>/dev/null | wc -l; }

SID='aaaaaaaa-0000-4000-8000-000000000001'
payload="{\"session_id\":\"$SID\",\"cwd\":\"/tmp/x\",\"hook_event_name\":\"Stop\",\"last_assistant_message\":\"Fini.\"}"

# ── hooks/event.sh ──────────────────────────────────────────────────────────

out=$(printf '%s' "$payload" | "$event" 2>&1); code=$?
check "sans dossier du chat, le script ne fait rien et réussit" \
    '[[ $code -eq 0 && -z $out && ! -e $XDG_RUNTIME_DIR/chat-meme ]]'

mkdir -p "$events" "$status"
out=$(printf '%s' "$payload" | "$event" 2>&1); code=$?
files=("$events"/*.json)
check "l'événement est déposé tel quel, sans sortie" \
    '[[ $code -eq 0 && -z $out && $(count "$events") -eq 1 && $(<"${files[0]}") == "$payload" ]]'
rm -f "$events"/*.json

special="{\"session_id\":\"$SID\",\"hook_event_name\":\"Stop\",\"last_assistant_message\":\"100 % \\\\n \\\"cité\\\" \\\\\\\\ été \$HOME \`x\` %s %d\"}"
printf '%s' "$special" | "$event"
files=("$events"/*.json)
check "les caractères spéciaux sont gardés à l'identique" '[[ $(<"${files[0]}") == "$special" ]]'
rm -f "$events"/*.json

printf '%s' "$payload" | "$event"
printf '%s' "$payload" | "$event"
check "deux événements donnent deux fichiers" '[[ $(count "$events") -eq 2 ]]'
rm -f "$events"/*.json

long=$(head -c 100000 /dev/zero | tr '\0' x)
whole="{\"session_id\":\"$SID\",\"hook_event_name\":\"Stop\",\"last_assistant_message\":\"$long On continue ?\"}"
printf '%s' "$whole" | "$event"; code=$?
files=("$events"/*.json)
check "un long message de 100 000 caractères passe en entier, fin comprise" \
    '[[ $code -eq 0 && $(<"${files[0]}") == "$whole" ]]'
rm -f "$events"/*.json

long=$(head -c 300000 /dev/zero | tr '\0' x)
printf '{"session_id":"%s","hook_event_name":"Stop","last_assistant_message":"%s"}' "$SID" "$long" | "$event"; code=$?
files=("$events"/*.json)
size=$(stat -c %s "${files[0]}" 2>/dev/null || echo 0)
check "un événement trop long est coupé à la limite, sans échec" '[[ $code -eq 0 && $size -gt 1000 && $size -le 250000 ]]'
check "un événement coupé garde son début" '[[ $(head -c 64 "${files[0]}") == "{\"session_id\":\"$SID\",\"hook_event"* ]]'
rm -f "$events"/*.json

"$event" </dev/null; code=$?
check "une entrée vide ne dépose rien" '[[ $code -eq 0 && $(count "$events") -eq 0 ]]'

for i in $(seq 1 300); do : > "$events/plein-$i.json"; done
printf '%s' "$payload" | "$event"; code=$?
check "au-delà du plafond, plus rien n'est empilé et un témoin le signale" \
    '[[ $code -eq 0 && $(count "$events") -eq 300 && -e $XDG_RUNTIME_DIR/chat-meme/overflow ]]'
rm -f "$events"/*.json "$XDG_RUNTIME_DIR/chat-meme/overflow"

chmod 500 "$events"
out=$(printf '%s' "$payload" | "$event" 2>&1); code=$?
check "un dossier où l'on ne peut pas écrire ne provoque ni sortie ni échec" '[[ $code -eq 0 && -z $out ]]'
chmod 700 "$events"

if command -v strace >/dev/null; then
    printf '%s' "$payload" > "$work/payload.json"
    strace -f -e trace=execve -o "$work/trace" "$event" < "$work/payload.json"
    check "le dépôt ne lance aucun autre programme que lui-même" '[[ $(grep -c "execve(" "$work/trace") -eq 1 ]]'
    rm -f "$events"/*.json
fi

start=${EPOCHREALTIME/[.,]/}
for i in $(seq 1 100); do printf '%s' "$payload" | "$event"; done
elapsed=$(( (${EPOCHREALTIME/[.,]/} - start) / 1000 ))
check "100 dépôts prennent moins de 2 s (ici ${elapsed} ms)" '[[ $elapsed -lt 2000 && $(count "$events") -eq 100 ]]'
rm -f "$events"/*.json
echo "Dépôt d'un événement : $((elapsed / 100)) ms en moyenne (100 essais)"

# ── hooks/statusline.sh ─────────────────────────────────────────────────────

json="{\"session_id\":\"$SID\",\"context_window\":{\"used_percentage\":43.2},\"rate_limits\":{\"five_hour\":{\"used_percentage\":20,\"resets_at\":1795542600}}}"

out=$(printf '%s' "$json" | "$bar" 2>&1); code=$?
check "sans commande d'origine, la barre est vide et le script réussit" '[[ $code -eq 0 && -z $out ]]'
check "les données de la barre sont déposées sous le nom de la session" '[[ $(<"$status/$SID.json") == "$json" ]]'

mkdir -p "$XDG_CONFIG_HOME/chat-meme"
printf '%s' "cat" > "$XDG_CONFIG_HOME/chat-meme/statusline-original"
out=$(printf '%s' "$json" | "$bar" 2>&1)
check "la commande d'origine reçoit le même JSON et sa sortie est rendue" '[[ $out == "$json" ]]'

printf '%s' "tr -d '\\n' | wc -c; printf 'fin\\n'" > "$XDG_CONFIG_HOME/chat-meme/statusline-original"
out=$(printf '%s' "$json" | "$bar" 2>&1)
check "une commande d'origine en deux parties fonctionne" '[[ $out == "${#json}"$'"'"'\n'"'"'"fin" ]]'

printf '%s' "exit 3" > "$XDG_CONFIG_HOME/chat-meme/statusline-original"
printf '%s' "$json" | "$bar"; code=$?
check "le code de retour de la commande d'origine est rendu" '[[ $code -eq 3 ]]'

printf '%s' "cat" > "$XDG_CONFIG_HOME/chat-meme/statusline-original"
rm -f "$status"/*.json
out=$(printf '%s' '{"model":"x"}' | "$bar" 2>&1)
check "sans identifiant de session, rien n'est déposé mais la barre fonctionne" \
    '[[ $out == "{\"model\":\"x\"}" && $(count "$status") -eq 0 ]]'

printf '%s' '{"session_id":"../../evasion"}' | "$bar" >/dev/null 2>&1
check "un identifiant de session douteux n'écrit rien hors du dossier" \
    '[[ $(count "$status") -eq 0 && ! -e $XDG_RUNTIME_DIR/evasion.json && ! -e $XDG_RUNTIME_DIR/chat-meme/evasion.json ]]'

rm -rf "$XDG_RUNTIME_DIR/chat-meme"
out=$(printf '%s' "$json" | "$bar" 2>&1)
check "sans dossier du chat, la barre fonctionne comme avant" '[[ $out == "$json" && ! -e $XDG_RUNTIME_DIR/chat-meme ]]'

echo "$((total - failed))/$total contrôles réussis"
exit $((failed > 0))
