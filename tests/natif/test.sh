#!/bin/bash
# Vérifie les commandes du programme natif qui ne montrent pas de fenêtre : script
# d'événement, barre d'état, installation et désinstallation, gestes au clavier.
# Tout se passe dans un faux dossier personnel ; rien n'est lu ni écrit ailleurs, et
# aucun écran n'est donné au programme (il ne peut donc pas ouvrir de fenêtre).
# Le programme doit avoir été compilé : tools/cargo-borne.sh build -p pacha
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
built="${CHAT_MEME_BINARY:-$root/natif/target/debug/pacha}"
[[ -x $built ]] || { echo "Programme absent : $built (compilez-le d'abord)." >&2; exit 2; }

work=$(mktemp -d "${TMPDIR:-/tmp}/pacha-natif.XXXXXX")
trap 'rm -rf "$work"' EXIT
export HOME="$work/home" XDG_RUNTIME_DIR="$work/run" XDG_CONFIG_HOME="$work/config"
export XDG_STATE_HOME="$work/state" XDG_DATA_HOME="$work/data"
# Les dossiers du système à part : une entrée de démarrage du paquet, s'il est installé, ne compte pas.
export XDG_CONFIG_DIRS="$work/xdg-systeme"
unset DISPLAY WAYLAND_DISPLAY CLAUDE_CONFIG_DIR
mkdir -p "$HOME/.claude" "$XDG_RUNTIME_DIR" "$work/bin"
# Le programme s'installe en se copiant : on part d'une copie, comme après un téléchargement.
cp "$built" "$work/bin/pacha"
cat="$work/bin/pacha"
installed="$XDG_DATA_HOME/pacha/pacha"
settings="$HOME/.claude/settings.json"
events="$XDG_RUNTIME_DIR/pacha/events"
status="$XDG_RUNTIME_DIR/pacha/status"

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
json() { python3 -I -c "import json,sys; d=json.load(open(sys.argv[1])); print(eval(sys.argv[2]))" "$settings" "$1"; }

SID='aaaaaaaa-0000-4000-8000-000000000001'
payload="{\"session_id\":\"$SID\",\"cwd\":\"/tmp/x\",\"hook_event_name\":\"Stop\",\"last_assistant_message\":\"Fini, « été ».\"}"

# ── aide et version ─────────────────────────────────────────────────────────
out=$("$cat" --version); check "la version s'affiche" '[[ $out == "pacha "[0-9]* ]]'
out=$("$cat" --help); check "l'aide liste les commandes" '[[ $out == *install* && $out == *etat* && $out == *silence* && $out == *jouer* && $out == *coin* ]]'
out=$("$cat" danser 2>&1); code=$?
check "une commande inconnue est refusée avec l'aide" '[[ $code -eq 2 && $out == *"Commande inconnue"* ]]'

# ── pacha hook ──────────────────────────────────────────────────────────
out=$(printf '%s' "$payload" | "$cat" hook 2>&1); code=$?
check "sans dossier du chat, le script d'événement ne fait rien et réussit" \
    '[[ $code -eq 0 && -z $out && ! -e $XDG_RUNTIME_DIR/pacha ]]'

mkdir -p "$events" "$status"
out=$(printf '%s' "$payload" | "$cat" hook 2>&1); code=$?
files=("$events"/*.json)
check "l'événement est déposé tel quel, sans sortie" \
    '[[ $code -eq 0 && -z $out && $(count "$events") -eq 1 && $(<"${files[0]}") == "$payload" ]]'
check "aucun fichier provisoire ne reste" '[[ $(ls -A "$events" | wc -l) -eq 1 ]]'
rm -f "$events"/*.json

for _ in 1 2 3 4 5; do printf '%s' "$payload" | "$cat" hook; done
check "cinq événements de suite donnent cinq fichiers" '[[ $(count "$events") -eq 5 ]]'
rm -f "$events"/*.json

out=$("$cat" hook < /dev/null 2>&1); code=$?
check "une entrée vide ne dépose rien" '[[ $code -eq 0 && $(count "$events") -eq 0 ]]'

head -c 600000 /dev/zero | tr '\0' 'x' | "$cat" hook
files=("$events"/*.json)
check "un événement démesuré est coupé à 250 000 caractères" '[[ $(wc -c < "${files[0]}") -eq 250000 ]]'
rm -f "$events"/*.json

for index in $(seq 1 300); do : > "$events/plein-$index.json"; done
printf '%s' "$payload" | "$cat" hook
check "au-delà de 300 événements en attente, on cesse d'empiler et on le note" \
    '[[ $(count "$events") -eq 300 && -e $XDG_RUNTIME_DIR/pacha/overflow ]]'
rm -f "$events"/*.json "$XDG_RUNTIME_DIR/pacha/overflow"

# ── pacha statusline ────────────────────────────────────────────────────
bar="{\"session_id\":\"$SID\",\"context_window\":{\"used_percentage\":42}}"
out=$(printf '%s' "$bar" | "$cat" statusline 2>&1); code=$?
check "sans commande d'origine, la barre est vide mais l'état est gardé" \
    '[[ $code -eq 0 && -z $out && $(<"$status/$SID.json") == "$bar" ]]'

mkdir -p "$XDG_CONFIG_HOME/pacha"
printf '%s' "read -r line; printf 'barre:%s' \"\${#line}\"" > "$XDG_CONFIG_HOME/pacha/statusline-original"
out=$(printf '%s' "$bar" | "$cat" statusline 2>&1); code=$?
check "la commande d'origine reçoit l'état et sa sortie devient la barre" '[[ $code -eq 0 && $out == "barre:${#bar}" ]]'

printf '%s' 'exit 7' > "$XDG_CONFIG_HOME/pacha/statusline-original"
printf '%s' "$bar" | "$cat" statusline; code=$?
check "le code de sortie de la commande d'origine est rendu" '[[ $code -eq 7 ]]'

rm -f "$status"/*.json
printf '%s' '{"session_id":"../../evasion"}' | "$cat" statusline
check "un numéro de session douteux n'écrit rien" '[[ $(count "$status") -eq 0 && ! -e $XDG_RUNTIME_DIR/evasion.json ]]'
rm -f "$XDG_CONFIG_HOME/pacha/statusline-original"

# ── pacha install / uninstall ───────────────────────────────────────────
cat > "$settings" <<'JSON'
{
  "model": "opus",
  "statusLine": {"type": "command", "command": "echo ma-barre", "refreshInterval": 30},
  "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "echo autre"}]}]}
}
JSON
before=$(<"$settings")

out=$("$cat" install --dry-run 2>&1); code=$?
check "une simulation ne change rien" '[[ $code -eq 0 && $(<"$settings") == "$before" && ! -e $installed ]]'

out=$("$cat" install --autostart 2>&1); code=$?
check "l'installation réussit et le dit" '[[ $code -eq 0 && $out == *"Installation terminée"* ]]'
check "le programme est copié à sa place" '[[ -x $installed ]] && cmp -s "$cat" "$installed"'
check "les sept événements appellent le programme installé" \
    '[[ $(json "sum(1 for e in d[\"hooks\"].values() for g in e for h in g[\"hooks\"] if h[\"command\"].endswith(\"pacha'"'"' hook\"))") -eq 7 ]]'
check "le script déjà là est gardé" '[[ $(json "d[\"hooks\"][\"Stop\"][0][\"hooks\"][0][\"command\"]") == "echo autre" ]]'
check "la barre d'état passe par le programme installé" \
    '[[ $(json "d[\"statusLine\"][\"command\"]") == "'"'"'$installed'"'"' statusline" ]]'
check "la commande d'origine de la barre est gardée" '[[ $(<"$XDG_CONFIG_HOME/pacha/statusline-original") == "echo ma-barre" ]]'
check "une sauvegarde des réglages d'avant existe" '[[ $(cat "$settings".avant-pacha-*) == "$before" ]]'
check "le lancement à l'ouverture de session est posé" 'grep -q "Exec=\"$installed\"" "$XDG_CONFIG_HOME/autostart/pacha.desktop"'

# La chaîne entière, telle que Claude Code la lance : la commande écrite dans les réglages.
command=$(json 'd["hooks"]["Stop"][1]["hooks"][0]["command"]')
printf '%s' "$payload" | sh -c "$command"
check "la commande écrite dans les réglages dépose bien l'événement" '[[ $(count "$events") -eq 1 ]]'
rm -f "$events"/*.json
command=$(json 'd["statusLine"]["command"]')
out=$(printf '%s' "$bar" | sh -c "$command")
check "la barre d'état enveloppée rend celle d'origine" '[[ $out == "ma-barre" && -s $status/$SID.json ]]'

out=$("$installed" etat 2>&1)
check "« etat » dit que le chat ne tourne pas et que Claude Code est branché" \
    '[[ $out == *"en marche            : non"* && $out == *"7 sur 7"* && $out == *"enveloppée (quotas"* ]]'

out=$("$installed" install 2>&1)
check "réinstaller ne double rien" '[[ $(json "len(d[\"hooks\"][\"Stop\"])") -eq 2 && $out == *"déjà enveloppée"* ]]'

out=$("$installed" uninstall 2>&1); code=$?
check "la désinstallation réussit" '[[ $code -eq 0 && $out == *"Désinstallation terminée"* ]]'
check "les réglages sont ceux d'avant" \
    '[[ $(python3 -I -c "import json,sys; print(json.load(open(sys.argv[1])) == json.loads(sys.argv[2]))" "$settings" "$before") == True ]]'
check "le lancement automatique est retiré" '[[ ! -e $XDG_CONFIG_HOME/autostart/pacha.desktop ]]'
check "le programme installé qui vient de servir reste en place" '[[ -x $installed ]]'
out=$("$cat" uninstall 2>&1)
check "lancée d'ailleurs, la désinstallation retire aussi le programme" '[[ ! -e $installed && $out == *"rien à retirer"* ]]'

# La barre d'état reste enveloppée (commande d'origine introuvable) : le programme reste.
rm -f "$settings".avant-* "$XDG_CONFIG_HOME/pacha/statusline-original"
printf '%s' "$before" > "$settings"
"$cat" install > /dev/null 2>&1
rm -f "$settings".avant-* "$XDG_CONFIG_HOME/pacha/statusline-original"
out=$("$cat" uninstall 2>&1)
check "une barre d'état qui reste enveloppée garde le programme qu'elle appelle" \
    '[[ -x $installed && $out == *"Programme gardé"* && $(json "d[\"statusLine\"][\"command\"]") == *"statusline" ]]'
printf '%s' 'echo ma-barre' > "$XDG_CONFIG_HOME/pacha/statusline-original"
out=$("$cat" uninstall 2>&1)
check "une fois la commande d'origine retrouvée, la désinstallation finit" \
    '[[ ! -e $installed && $(json "d[\"statusLine\"][\"command\"]") == "echo ma-barre" ]]'
rm -f "$settings".avant-*

printf '%s' '[1, 2]' > "$settings"
out=$("$cat" install 2>&1); code=$?
check "des réglages inattendus ne sont pas touchés, et c'est dit" \
    '[[ $code -eq 1 && $(<"$settings") == "[1, 2]" && $out == *"pas un objet"* ]]'

# ── dossier de Claude Code déplacé (CLAUDE_CONFIG_DIR) ──────────────────────
# Le terminal de l'installation connaît la variable ; le chat lancé à l'ouverture de
# session, et les commandes tapées ailleurs, ne la voient pas : elle est retenue.
moved="$work/claude-pro"
mkdir -p "$moved"
printf '%s' '{"model": "opus"}' > "$moved/settings.json"
memo="$XDG_CONFIG_HOME/pacha/claude-dir"
out=$(CLAUDE_CONFIG_DIR="$moved" "$cat" install 2>&1); code=$?
check "l'installation suit le dossier de Claude Code que dit l'environnement" \
    '[[ $code -eq 0 && $(<"$moved/settings.json") == *"pacha"*hook* && $(<"$settings") == "[1, 2]" ]]'
check "ce dossier est retenu, et c'est dit" '[[ $(<"$memo") == "$moved" && $out == *"retenu : $moved"* ]]'
out=$("$installed" etat 2>&1)
check "sans la variable, « etat » regarde quand même au bon endroit" '[[ $out == *"7 sur 7"* ]]'
out=$("$cat" uninstall 2>&1); code=$?
check "sans la variable, la désinstallation défait quand même les bons réglages" \
    '[[ $code -eq 0 && $(<"$moved/settings.json") != *"pacha"* && ! -e $installed ]]'
printf '%s' '{"model": "opus"}' > "$settings"
out=$("$cat" install 2>&1); code=$?
check "une installation sans la variable revient au dossier habituel et l'oublie" \
    '[[ $code -eq 0 && ! -e $memo && $(<"$settings") == *"pacha"*hook* && $(<"$moved/settings.json") != *"pacha"* ]]'
"$cat" uninstall > /dev/null 2>&1
rm -f "$settings".avant-* "$settings".avant-retrait-* "$moved"/settings.json.avant-*

# ── dossier d'exécution qui survit à la session (macOS, Windows) ────────────
# Sans XDG_RUNTIME_DIR, les événements iraient s'entasser sous le dossier personnel
# chaque fois que le chat est arrêté : rien n'est déposé si aucun chat ne tourne.
lasting="$HOME/.cache/pacha"
mkdir -p "$lasting/events" "$lasting/status" "$XDG_STATE_HOME/pacha"
printf '%s' "$payload" | env -u XDG_RUNTIME_DIR "$cat" hook
printf '%s' "$bar" | env -u XDG_RUNTIME_DIR "$cat" statusline
check "sans chat en marche, rien n'est déposé dans un dossier qui survit à la session" \
    '[[ $(count "$lasting/events") -eq 0 && $(count "$lasting/status") -eq 0 ]]'
# Un chat qui tourne tient son verrou : on le tient à sa place.
: > "$XDG_STATE_HOME/pacha/pacha.lock"
exec 8< "$XDG_STATE_HOME/pacha/pacha.lock"
flock -x 8
printf '%s' "$payload" | env -u XDG_RUNTIME_DIR "$cat" hook
printf '%s' "$bar" | env -u XDG_RUNTIME_DIR "$cat" statusline
check "avec un chat en marche, l'événement et l'état de la barre y sont déposés" \
    '[[ $(count "$lasting/events") -eq 1 && $(count "$lasting/status") -eq 1 ]]'
out=$(env -u XDG_RUNTIME_DIR "$cat" 2>&1); code=$?
check "un second chat refuse de démarrer tant que le premier tient le verrou" '[[ $code -eq 1 && $out == *"tourne déjà"* ]]'
exec 8<&-
rm -rf "$lasting"

# ── gestes au clavier, chat arrêté ──────────────────────────────────────────
out=$("$cat" essai 2>&1); code=$?
check "sans chat en marche, « essai » échoue en le disant" '[[ $code -eq 1 && $out == *"ne tourne pas"* ]]'
check "une commande refusée ne laisse pas de fichier" '[[ $(count "$events") -eq 0 ]]'

out=$("$cat" jouer 2>&1); code=$?
check "sans chat en marche, « jouer » échoue en le disant" '[[ $code -eq 1 && $out == *"ne tourne pas"* ]]'

out=$("$cat" silence on 2>&1); code=$?
check "« silence on » sans chat est noté pour son prochain démarrage" \
    '[[ $code -eq 0 && $(<"$XDG_CONFIG_HOME/pacha/prefs.json") == *"\"quiet\":true"* ]]'
"$cat" discret on > /dev/null 2>&1
check "un second réglage garde le premier" \
    '[[ $(<"$XDG_CONFIG_HOME/pacha/prefs.json") == *"\"quiet\":true"* && $(<"$XDG_CONFIG_HOME/pacha/prefs.json") == *"\"discreet\":true"* ]]'
out=$("$cat" silence peut-etre 2>&1); code=$?
check "« silence » demande on ou off" '[[ $code -eq 2 ]]'

# ── lancé depuis un terminal ────────────────────────────────────────────────
# Sous un faux terminal (« script »), le chat se relance détaché et rend la main ;
# sans display, le chat détaché s'arrête tout seul après avoir pris son verrou.
rm -rf "$XDG_STATE_HOME/pacha"
start=$(date +%s%N)
out=$(script -qec "$cat" /dev/null < /dev/null 2>&1); code=$?
elapsed=$(( ($(date +%s%N) - start) / 1000000 ))
check "lancé depuis un terminal, il rend la main aussitôt, sans rien dire ($elapsed ms)" \
    '[[ $code -eq 0 && -z ${out//[$'"'"'\r\n'"'"']/} && $elapsed -lt 1000 ]]'
for _ in $(seq 20); do [[ -e $XDG_STATE_HOME/pacha/pacha.lock ]] && break; sleep 0.1; done
check "le chat détaché a bien démarré" '[[ -e $XDG_STATE_HOME/pacha/pacha.lock ]]'
out=$("$cat" < /dev/null 2>&1); code=$?
check "sorties redirigées : il reste au premier plan" '[[ $code -ne 0 && $out == *"[pacha]"* ]]'

out=$("$cat" stop 2>&1); code=$?
check "« stop » pose le fichier d'arrêt" '[[ $code -eq 0 && -e $XDG_CONFIG_HOME/pacha/stop ]]'
out=$("$cat" essai 2>&1); code=$?
check "à l'arrêt, les gestes le disent" '[[ $code -eq 1 && $out == *"à l'"'"'arrêt"* ]]'

out=$("$cat" 2>&1); code=$?
check "à l'arrêt, le chat ne s'ouvre pas et le dit" '[[ $code -eq 0 && $out == *"à l'"'"'arrêt"* ]]'

# ── lecteur de sons ─────────────────────────────────────────────────────────
nosound="$work/sans-son"; mkdir -p "$nosound"
for tool in sh env cat; do ln -sf "$(command -v $tool)" "$nosound/$tool"; done
out=$(PATH="$nosound" "$cat" etat 2>&1)
check "« etat » dit qu'aucun lecteur de sons n'est là" '[[ $out == *"lecteur de sons      : aucun, le chat se tait"* ]]'
printf '#!/bin/sh\nexit 0\n' > "$nosound/pw-play"; chmod +x "$nosound/pw-play"
out=$(PATH="$nosound" "$cat" etat 2>&1)
check "« etat » nomme le lecteur de sons trouvé" '[[ $out == *"lecteur de sons      : pw-play"* ]]'

# ── le passage de l'ancien nom (chat-meme) à Pacha ─────────────────────────
# Juste après l'installation du paquet, Claude Code appelle encore « chat-meme » (un lien
# vers pacha), et le chat n'a pas encore été lancé : la barre d'état doit rester la même.
old="$work/ancien"
mkdir -p "$old/config/chat-meme" "$old/home/.claude" "$old/run"
printf '%s' "read -r line; printf 'ancienne:%s' \"\${#line}\"" > "$old/config/chat-meme/statusline-original"
printf '%s' '{"quiet":true}' > "$old/config/chat-meme/prefs.json"
in_old() { env HOME="$old/home" XDG_CONFIG_HOME="$old/config" XDG_RUNTIME_DIR="$old/run" XDG_STATE_HOME="$old/state" XDG_DATA_HOME="$old/data" "$@"; }
ln -s pacha "$work/bin/chat-meme"
out=$(printf '%s' "$bar" | in_old "$work/bin/chat-meme" statusline 2>&1); code=$?
check "appelée sous l'ancien nom avant tout lancement, la barre d'état garde sa commande d'origine" '[[ $code -eq 0 && $out == "ancienne:${#bar}" ]]'
check "les réglages de l'ancien nom sont repris" '[[ $(<"$old/config/pacha/prefs.json") == "{\"quiet\":true}" ]]'
out=$(printf '%s' "$payload" | in_old "$work/bin/chat-meme" hook 2>&1); code=$?
check "le script d'événement sous l'ancien nom ne dit rien et réussit" '[[ $code -eq 0 && -z $out ]]'

# ── sorties fermées ─────────────────────────────────────────────────────────
"$cat" --help >&- 2>&-; code=$?
check "une sortie fermée n'arrête pas le programme en catastrophe" '[[ $code -eq 0 ]]'
"$cat" danser >&- 2>&-; code=$?
check "ni une sortie d'erreur fermée" '[[ $code -eq 2 ]]'

echo "$((total - failed))/$total contrôles réussis"
(( failed == 0 ))
