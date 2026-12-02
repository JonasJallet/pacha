#!/bin/bash
# Essaie install.sh et uninstall.sh sur un faux dossier personnel. Les vrais
# réglages de Claude Code et de GNOME ne sont ni lus ni modifiés (--no-gnome).
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/chat-meme-install.XXXXXX")
trap 'rm -rf "$work"' EXIT

export HOME="$work/home" XDG_RUNTIME_DIR="$work/run"
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_STATE_HOME CLAUDE_CONFIG_DIR
mkdir -p "$HOME/.claude" "$XDG_RUNTIME_DIR"

# Faux gsettings : garde les valeurs dans des fichiers, pour essayer aussi l'étape
# GNOME sans toucher aux vrais réglages.
export GSETTINGS_STUB="$work/gsettings"
mkdir -p "$GSETTINGS_STUB" "$work/bin"
cat > "$work/bin/gsettings" <<'STUB'
#!/bin/bash
case "$1" in
    get) cat "$GSETTINGS_STUB/$3" 2>/dev/null || echo "@as []" ;;
    set) printf '%s\n' "$4" > "$GSETTINGS_STUB/$3" ;;
esac
STUB
chmod +x "$work/bin/gsettings"
gs() { cat "$GSETTINGS_STUB/$1" 2>/dev/null; }
settings="$HOME/.claude/settings.json"
extension="$HOME/.local/share/gnome-shell/extensions/chat-meme@jonas.local"
lib="$HOME/.local/share/chat-meme"

total=0
failed=0
check() {
    total=$((total + 1))
    if ! eval "$2"; then
        failed=$((failed + 1))
        echo "ÉCHEC  $1"
    fi
}
# Interroge un fichier JSON par une expression Python sur la variable « s ».
ask() { python3 -I -c "import json,sys; s=json.load(open(sys.argv[1])); print($2)" "$1"; }

original_bar="cat; printf 'fin\\n'"
python3 -I - "$settings" "$original_bar" <<'EOF'
import json, sys
json.dump({
    'model': 'un-modele',
    'statusLine': {'type': 'command', 'command': sys.argv[2], 'refreshInterval': 30},
    'hooks': {'Stop': [{'hooks': [{'type': 'command', 'command': '/autre/plugin.sh'}]}]},
    'theme': 'dark',
}, open(sys.argv[1], 'w'), indent=2)
EOF
cp "$settings" "$work/settings.origine.json"

# ── simulation ───────────────────────────────────────────────────────────────
"$root/install.sh" --dry-run --no-gnome > "$work/dry.log" 2>&1; code=$?
check "la simulation réussit et ne change rien" \
    '[[ $code -eq 0 ]] && cmp -s "$settings" "$work/settings.origine.json" && [[ ! -e $extension && ! -e $lib ]]'

# ── installation ─────────────────────────────────────────────────────────────
"$root/install.sh" --no-gnome > "$work/install.log" 2>&1; code=$?
check "l'installation réussit" '[[ $code -eq 0 ]]'
for file in metadata.json extension.js ui/style.js core/settings.js core/engine.js core/reader.js core/conductor.js core/scheduler.js ui/cat.js ui/controller.js data/langues/fr.json data/settings.json images/poli.png images/malade.png; do
    check "l'extension contient $file" '[[ -f $extension/$file ]]'
done
# Pas de feuille de style : le Shell rechargerait tout son thème à chaque déverrouillage.
check "l'extension n'a pas de feuille de style" '[[ ! -e $extension/stylesheet.css ]]'
check "les scripts sont installés et exécutables" '[[ -x $lib/hooks/event.sh && -x $lib/hooks/statusline.sh ]]'
check "la commande chat-meme est accessible" '"$HOME/.local/bin/chat-meme" --help >/dev/null'
check "les réglages restent du JSON valide" 'ask "$settings" "1" >/dev/null'
events=$(ask "$settings" "sorted(e for e,g in s['hooks'].items() if any('chat-meme/hooks/event.sh' in h['command'] for x in g for h in x['hooks']))")
check "les sept événements sont suivis" \
    '[[ $events == "['"'"'Notification'"'"', '"'"'PermissionRequest'"'"', '"'"'SessionEnd'"'"', '"'"'SessionStart'"'"', '"'"'Stop'"'"', '"'"'StopFailure'"'"', '"'"'UserPromptSubmit'"'"']" ]]'
check "chaque script d'événement est lancé sans faire attendre la session" \
    '[[ $(ask "$settings" "all(h.get(\"async\") is True for g in s[\"hooks\"].values() for x in g for h in x[\"hooks\"] if \"chat-meme\" in h[\"command\"])") == True ]]'
check "le script d'un autre outil est gardé" \
    '[[ $(ask "$settings" "[h[\"command\"] for x in s[\"hooks\"][\"Stop\"] for h in x[\"hooks\"]].count(\"/autre/plugin.sh\")") == 1 ]]'
check "les autres réglages sont gardés" '[[ $(ask "$settings" "s[\"model\"] + s[\"theme\"] + str(s[\"statusLine\"][\"refreshInterval\"])") == un-modeledark30 ]]'
check "la barre d'état passe par l'enveloppe du chat" '[[ $(ask "$settings" "s[\"statusLine\"][\"command\"]") == "'"'"'$lib/hooks/statusline.sh'"'"'" ]]'
check "la commande d'origine de la barre est gardée" '[[ $(<"$HOME/.config/chat-meme/statusline-original") == "$original_bar" ]]'
check "une sauvegarde des réglages existe" 'compgen -G "$settings.avant-chat-meme-*" >/dev/null'

# ── les commandes installées fonctionnent telles que Claude Code les lancera ──
mkdir -p "$XDG_RUNTIME_DIR/chat-meme/events" "$XDG_RUNTIME_DIR/chat-meme/status"
stop_command=$(ask "$settings" "[h['command'] for x in s['hooks']['Stop'] for h in x['hooks'] if 'chat-meme' in h['command']][0]")
payload='{"session_id":"aaaaaaaa-0000-4000-8000-000000000001","hook_event_name":"Stop"}'
out=$(printf '%s' "$payload" | sh -c "$stop_command" 2>&1); code=$?
check "la commande d'événement installée dépose l'événement" \
    '[[ $code -eq 0 && -z $out && $(find "$XDG_RUNTIME_DIR/chat-meme/events" -name "*.json" | wc -l) -eq 1 ]]'
bar_command=$(ask "$settings" "s['statusLine']['command']")
out=$(printf '%s' "$payload" | sh -c "$bar_command" 2>&1)
check "la barre d'état installée rend la sortie de la commande d'origine" '[[ $out == "$payload"$'"'"'\n'"'"'"fin" ]]'
check "la barre d'état installée dépose les données pour le chat" \
    '[[ -f $XDG_RUNTIME_DIR/chat-meme/status/aaaaaaaa-0000-4000-8000-000000000001.json ]]'

# ── une seconde installation ne double rien ─────────────────────────────────
"$root/install.sh" --no-gnome > "$work/install2.log" 2>&1; code=$?
count=$(ask "$settings" "sum('chat-meme/hooks/event.sh' in h['command'] for g in s['hooks'].values() for x in g for h in x['hooks'])")
check "installer deux fois ne double pas les scripts" '[[ $code -eq 0 && $count -eq 7 ]]'
check "installer deux fois garde la vraie commande d'origine de la barre" \
    '[[ $(<"$HOME/.config/chat-meme/statusline-original") == "$original_bar" ]]'

# ── désinstallation ──────────────────────────────────────────────────────────
: > "$HOME/.config/chat-meme/prefs.json"
"$root/uninstall.sh" --no-gnome > "$work/uninstall.log" 2>&1; code=$?
check "la désinstallation réussit" '[[ $code -eq 0 ]]'
same=$(python3 -I -c "import json,sys; print(json.load(open(sys.argv[1])) == json.load(open(sys.argv[2])))" "$settings" "$work/settings.origine.json")
check "les réglages de Claude Code sont revenus à leur état d'origine" '[[ $same == True ]]'
check "l'extension, les scripts et la commande sont retirés" '[[ ! -e $extension && ! -e $lib && ! -e $HOME/.local/bin/chat-meme ]]'
check "les préférences sont gardées" '[[ -f $HOME/.config/chat-meme/prefs.json ]]'
"$root/uninstall.sh" --no-gnome --purge > "$work/uninstall2.log" 2>&1; code=$?
check "une seconde désinstallation réussit et --purge retire les préférences" '[[ $code -eq 0 && ! -e $HOME/.config/chat-meme ]]'

# ── droits et lien symbolique des réglages ───────────────────────────────────
mkdir -p "$work/ailleurs"
cp "$work/settings.origine.json" "$work/ailleurs/settings.json"
chmod 600 "$work/ailleurs/settings.json"
rm -f "$settings" "$settings".*
ln -s "$work/ailleurs/settings.json" "$settings"
"$root/install.sh" --no-gnome > "$work/install4.log" 2>&1; code=$?
check "des réglages en lien symbolique restent un lien, et c'est la cible qui est modifiée" \
    '[[ $code -eq 0 && -L $settings ]] && grep -q "chat-meme/hooks/event.sh" "$work/ailleurs/settings.json"'
check "les droits des réglages sont gardés" '[[ $(stat -c %a "$work/ailleurs/settings.json") == 600 ]]'

# ── désinstallation partielle : les scripts encore appelés restent en place ──
"$root/uninstall.sh" --no-gnome --no-claude --purge > "$work/uninstall3.log" 2>&1; code=$?
check "une désinstallation sans les réglages Claude garde les scripts qu'ils appellent" \
    '[[ $code -eq 0 && -x $lib/hooks/event.sh && -x $lib/hooks/statusline.sh && -f $HOME/.config/chat-meme/statusline-original ]]'
out=$(printf '%s' "$payload" | sh -c "$(ask "$settings" "s['statusLine']['command']")" 2>&1)
check "après une désinstallation partielle, la barre d'état fonctionne encore" '[[ $out == "$payload"$'"'"'\n'"'"'"fin" ]]'
"$root/uninstall.sh" --no-gnome > "$work/uninstall4.log" 2>&1; code=$?
same=$(python3 -I -c "import json,sys; print(json.load(open(sys.argv[1])) == json.load(open(sys.argv[2])))" "$work/ailleurs/settings.json" "$work/settings.origine.json")
check "la désinstallation complète finit le travail" '[[ $code -eq 0 && $same == True && ! -e $lib && -L $settings ]]'
check "les droits des réglages sont gardés après la désinstallation" '[[ $(stat -c %a "$work/ailleurs/settings.json") == 600 ]]'

# ── étape GNOME, avec le faux gsettings ──────────────────────────────────────
rm -f "$settings"; cp "$work/settings.origine.json" "$settings"
echo "['ding@rastersoft.com', 'ubuntu-dock@ubuntu.com']" > "$GSETTINGS_STUB/enabled-extensions"
echo "['chat-meme@jonas.local']" > "$GSETTINGS_STUB/disabled-extensions"
echo "true" > "$GSETTINGS_STUB/disable-user-extensions"
PATH="$work/bin:$PATH" "$root/install.sh" > "$work/install5.log" 2>&1; code=$?
check "l'installation ajoute le chat aux extensions actives, une seule fois" \
    '[[ $code -eq 0 && $(gs enabled-extensions) == "['"'"'ding@rastersoft.com'"'"', '"'"'ubuntu-dock@ubuntu.com'"'"', '"'"'chat-meme@jonas.local'"'"']" ]]'
check "l'installation retire le chat des extensions désactivées" '[[ $(gs disabled-extensions) == "@as []" ]]'
check "l'installation réautorise les extensions d'utilisateur" '[[ $(gs disable-user-extensions) == false ]]'
PATH="$work/bin:$PATH" "$root/install.sh" > "$work/install6.log" 2>&1
check "une seconde installation ne double pas l'activation" \
    '[[ $(gs enabled-extensions) == "['"'"'ding@rastersoft.com'"'"', '"'"'ubuntu-dock@ubuntu.com'"'"', '"'"'chat-meme@jonas.local'"'"']" ]]'
PATH="$work/bin:$PATH" "$root/uninstall.sh" > "$work/uninstall5.log" 2>&1; code=$?
check "la désinstallation retire le chat des extensions actives" \
    '[[ $code -eq 0 && $(gs enabled-extensions) == "['"'"'ding@rastersoft.com'"'"', '"'"'ubuntu-dock@ubuntu.com'"'"']" ]]'
check "la désinstallation remet le réglage des extensions d'utilisateur comme avant" '[[ $(gs disable-user-extensions) == true ]]'

# ── réglages de forme inattendue ─────────────────────────────────────────────
"$root/uninstall.sh" --no-gnome --purge > /dev/null 2>&1
rm -f "$settings" "$settings".*
printf '\xef\xbb\xbf{"hooks": {"Stop": null, "Notification": [{"hooks": null}, "texte", {"hooks": ["texte", {"type": "command", "command": "/autre.sh"}]}]}}' > "$settings"
"$root/install.sh" --no-gnome > "$work/install7.log" 2>&1; code=$?
check "des réglages avec marque d'ordre d'octets et formes inattendues sont acceptés" \
    '[[ $code -eq 0 && $(ask "$settings" "len([h for g in s[\"hooks\"][\"Stop\"] for h in g[\"hooks\"] if \"chat-meme\" in h[\"command\"]])") == 1 ]]'
check "les entrées de forme inattendue sont gardées telles quelles" \
    '[[ $(ask "$settings" "s[\"hooks\"][\"Notification\"][:3] == [{\"hooks\": None}, \"texte\", {\"hooks\": [\"texte\", {\"type\": \"command\", \"command\": \"/autre.sh\"}]}]") == True ]]'
"$root/uninstall.sh" --no-gnome > "$work/uninstall7.log" 2>&1; code=$?
check "la désinstallation rend ces réglages sans les scripts du chat" \
    '[[ $code -eq 0 ]] && ! grep -q "chat-meme" "$settings" && [[ $(ask "$settings" "s[\"hooks\"][\"Notification\"][1]") == texte ]]'

rm -f "$settings" "$settings".*
echo '[1, 2]' > "$settings"
"$root/install.sh" --no-gnome > "$work/install8.log" 2>&1; code=$?
check "des réglages qui ne sont pas un objet sont laissés intacts, et l'installation le dit sans s'arrêter" \
    '[[ $code -eq 0 && $(<"$settings") == "[1, 2]" ]] && grep -q "pas un objet JSON" "$work/install8.log" && [[ -f $extension/metadata.json ]]'
"$root/uninstall.sh" --no-gnome > "$work/uninstall8.log" 2>&1; code=$?
check "la désinstallation va au bout malgré des réglages illisibles" '[[ $code -eq 0 && ! -e $extension ]]'

: > "$settings"
"$root/install.sh" --no-gnome > "$work/install9.log" 2>&1; code=$?
check "un fichier de réglages vide est traité comme des réglages vides" \
    '[[ $code -eq 0 && $(ask "$settings" "len(s[\"hooks\"])") == 7 ]]'
"$root/uninstall.sh" --no-gnome --purge > /dev/null 2>&1

# ── barre d'état enveloppée, commande d'origine perdue ───────────────────────
rm -f "$settings" "$settings".*; cp "$work/settings.origine.json" "$settings"
"$root/install.sh" --no-gnome > /dev/null 2>&1
rm -rf "$HOME/.config/chat-meme"
"$root/install.sh" --no-gnome > "$work/install10.log" 2>&1; code=$?
check "la commande d'origine de la barre, perdue, est retrouvée dans une sauvegarde" \
    '[[ $code -eq 0 && $(<"$HOME/.config/chat-meme/statusline-original") == "$original_bar" ]]'
rm -rf "$HOME/.config/chat-meme"
"$root/uninstall.sh" --no-gnome > "$work/uninstall10.log" 2>&1; code=$?
same=$(python3 -I -c "import json,sys; print(json.load(open(sys.argv[1])) == json.load(open(sys.argv[2])))" "$settings" "$work/settings.origine.json")
check "sans commande d'origine gardée, la désinstallation la retrouve aussi" '[[ $code -eq 0 && $same == True && ! -e $lib ]]'

# ── aide ─────────────────────────────────────────────────────────────────────
check "l'aide des deux scripts ne montre pas de code" \
    '! "$root/install.sh" --help | grep -q "set -euo" && ! "$root/uninstall.sh" --help | grep -q "set -euo" && "$root/install.sh" --help | grep -q "dry-run"'

# ── sans réglages Claude Code ────────────────────────────────────────────────
rm -f "$settings" "$settings".*
"$root/install.sh" --no-gnome > "$work/install3.log" 2>&1; code=$?
check "sans réglages de Claude Code, l'installation réussit et le dit" '[[ $code -eq 0 ]] && grep -q "introuvables" "$work/install3.log"'

echo "$((total - failed))/$total contrôles réussis"
(( failed > 0 )) && { echo "--- journal de l'installation"; tail -20 "$work/install.log"; }
exit $((failed > 0))
