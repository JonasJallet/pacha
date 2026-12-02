#!/bin/bash
# Installe le chat-meme pour l'utilisateur courant. Tout se passe dans son dossier
# personnel ; aucun droit d'administrateur, aucune compilation, aucun paquet.
#
# Ce que fait ce script :
#   1. assemble l'extension dans ~/.local/share/gnome-shell/extensions/ ;
#   2. copie les deux scripts et la commande « chat-meme » dans ~/.local/share/chat-meme/ ;
#   3. ajoute les scripts d'événement aux réglages de Claude Code et enveloppe la
#      barre d'état (sauvegarde des réglages avant toute modification) ;
#   4. demande à GNOME d'activer l'extension, et autorise les extensions
#      d'utilisateur si elles étaient coupées.
# Le chat apparaît à la prochaine ouverture de session.
#
# Options : --dry-run (montre sans rien changer), --no-claude (étape 3 sautée),
#           --no-gnome (étape 4 sautée). uninstall.sh défait tout.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
uuid="chat-meme@jonas.local"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
config="${XDG_CONFIG_HOME:-$HOME/.config}/chat-meme"
extension="$data/gnome-shell/extensions/$uuid"
lib="$data/chat-meme"
bin="$HOME/.local/bin"
claude="${CLAUDE_CONFIG_DIR:-$HOME/.claude}"
settings="$claude/settings.json"

dry=0
with_claude=1
with_gnome=1
for arg in "$@"; do
    case "$arg" in
        --dry-run) dry=1 ;;
        --no-claude) with_claude=0 ;;
        --no-gnome) with_gnome=0 ;;
        -h|--help) sed -n '2,/^[^#]/{/^#/p}' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "Option inconnue : $arg" >&2; exit 2 ;;
    esac
done

say() { echo "• $*"; }
run() { if (( dry )); then echo "  (simulation) $*"; else "$@"; fi; }

# Rend une liste gsettings (« ['a', 'b'] » ou « @as [] ») avec ou sans l'extension.
list_edit() {
    python3 -I -c "
import ast, sys
items = ast.literal_eval(sys.argv[1].replace('@as ', '').strip() or '[]')
items = [item for item in items if item != sys.argv[3]]
if sys.argv[2] == 'add':
    items.append(sys.argv[3])
print(str(items) if items else '@as []')" "$1" "$2" "$uuid"
}

command -v python3 >/dev/null || { echo "python3 est nécessaire pour modifier les réglages de Claude Code." >&2; exit 1; }
if command -v gnome-shell >/dev/null; then
    version=$(gnome-shell --version | grep -oE '[0-9]+' | head -1)
    if [[ $version != 50 ]]; then
        echo "Ce chat a été écrit et essayé pour GNOME Shell 50 ; version trouvée : ${version:-inconnue}." >&2
        echo "Il ne se chargera pas sur une autre version (metadata.json, champ shell-version)." >&2
    fi
fi

say "Extension → $extension"
# L'extension est assemblée : ce qui est propre à GNOME (extension/) et ce qui est
# partagé (core/, data/). Le banc d'essai passe par le même script.
if (( dry )); then
    echo "  (simulation) $here/scripts/assemble-extension.sh $extension"
else
    "$here/scripts/assemble-extension.sh" "$extension" > /dev/null
fi

say "Scripts et commande → $lib"
run mkdir -p "$lib/hooks" "$lib/bin" "$bin" "$config"
run cp "$here/hooks/event.sh" "$here/hooks/statusline.sh" "$lib/hooks/"
run cp "$here/bin/chat-meme" "$lib/bin/"
run chmod +x "$lib/hooks/event.sh" "$lib/hooks/statusline.sh" "$lib/bin/chat-meme"
run ln -sf "$lib/bin/chat-meme" "$bin/chat-meme"

if (( with_claude )); then
    if [[ -f $settings ]]; then
        say "Réglages de Claude Code → $settings"
        claude_failed=0
        python3 -I - "$settings" "$lib/hooks" "$config" "$dry" <<'EOF' || claude_failed=1
import glob, json, os, shutil, stat, sys, time

path, hooks_dir, config_dir, dry = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4] == '1'
real = os.path.realpath(path)

# Écriture prudente : on suit un éventuel lien symbolique, on garde les droits du
# fichier, et on renonce si Claude Code a réécrit ses réglages entre-temps.
def write_back(settings):
    with open(real, encoding='utf-8-sig') as source:
        if source.read() != raw:
            raise SystemExit("  les réglages ont changé pendant l'opération : rien n'est écrit, relancez le script.")
    mode = stat.S_IMODE(os.stat(real).st_mode)
    temporary = f"{real}.chat-meme-tmp"
    descriptor = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, mode)
    with os.fdopen(descriptor, 'w', encoding='utf-8') as target:
        json.dump(settings, target, indent=2, ensure_ascii=False)
        target.write('\n')
    os.chmod(temporary, mode)
    os.replace(temporary, real)

EVENTS = ['SessionStart', 'UserPromptSubmit', 'PermissionRequest', 'Notification', 'Stop', 'StopFailure', 'SessionEnd']
event_command = f"'{hooks_dir}/event.sh'"
bar_command = f"'{hooks_dir}/statusline.sh'"


def backup_name(label):
    """Nom d'une nouvelle sauvegarde ; une sauvegarde existante n'est jamais écrasée."""
    base = f"{path}.{label}-{time.strftime('%Y%m%d-%H%M%S')}"
    candidate, number = base, 1
    while os.path.exists(candidate):
        number += 1
        candidate = f"{base}-{number}"
    return candidate

def original_from_backups():
    """Commande de barre d'état d'avant le chat, lue dans la sauvegarde la plus récente qui en porte une."""
    for backup in sorted(glob.glob(f"{path}.avant-chat-meme-*"), reverse=True):
        try:
            with open(backup, encoding='utf-8-sig') as source:
                command = (json.load(source).get('statusLine') or {}).get('command')
        except Exception:
            continue
        if isinstance(command, str) and 'chat-meme/hooks/statusline.sh' not in command:
            return command
    return None

with open(real, encoding='utf-8-sig') as source:
    raw = source.read()
# Un fichier vide vaut des réglages vides ; tout ce qui n'est pas un objet est refusé.
settings = json.loads(raw) if raw.strip() else {}
if not isinstance(settings, dict):
    raise SystemExit("  réglages inattendus (pas un objet JSON) : rien n'est modifié.")

hooks = settings.get('hooks')
# Des scripts d'événement d'une forme inconnue ne sont pas à nous : plutôt renoncer
# que les écraser.
if hooks is None:
    hooks = {}
if not isinstance(hooks, dict) or any(hooks.get(event) is not None and not isinstance(hooks.get(event), list) for event in EVENTS):
    raise SystemExit("  réglages inattendus (« hooks » n'a pas la forme prévue par Claude Code) : rien n'est modifié.")
def is_ours(hook):
    return isinstance(hook, dict) and 'chat-meme/hooks/event.sh' in str(hook.get('command') or '')

for event in EVENTS:
    groups = hooks.get(event)
    kept = []
    # Ce qui a une forme inattendue est gardé tel quel : ce n'est pas au chat d'y toucher.
    for group in groups if isinstance(groups, list) else []:
        if not isinstance(group, dict) or not isinstance(group.get('hooks'), list):
            kept.append(group)
            continue
        others = [hook for hook in group['hooks'] if not is_ours(hook)]
        if others:
            kept.append({**group, 'hooks': others})
    kept.append({'hooks': [{'type': 'command', 'command': event_command, 'async': True}]})
    hooks[event] = kept
settings['hooks'] = hooks
print(f"  scripts d'événement : {', '.join(EVENTS)}")

bar = settings.get('statusLine')
original = None
if isinstance(bar, dict) and bar.get('type') == 'command' and isinstance(bar.get('command'), str):
    if 'chat-meme/hooks/statusline.sh' in bar['command']:
        if os.path.exists(os.path.join(config_dir, 'statusline-original')):
            print("  barre d'état : déjà enveloppée")
        else:
            # L'enveloppe est en place mais la commande d'origine a disparu : sans elle,
            # la barre d'état reste vide. On la reprend dans une sauvegarde des réglages.
            original = original_from_backups()
            if original is None:
                print("  barre d'état : enveloppée, mais la commande d'origine est introuvable ; la barre restera vide.")
                print("  Pour la remettre : /claude-hud:setup dans Claude Code, puis relancez install.sh.")
            else:
                print("  barre d'état : commande d'origine retrouvée dans une sauvegarde des réglages")
    else:
        original = bar['command']
        settings['statusLine'] = {**bar, 'command': bar_command}
        print("  barre d'état : enveloppée ; la commande d'origine est gardée dans statusline-original")
else:
    print("  barre d'état : aucune commande configurée ; le chat n'aura ni quota ni contexte")

if dry:
    raise SystemExit
backup = backup_name('avant-chat-meme')
shutil.copy2(real, backup)
print(f"  sauvegarde : {backup}")
if original is not None:
    os.makedirs(config_dir, exist_ok=True)
    with open(os.path.join(config_dir, 'statusline-original'), 'w', encoding='utf-8') as target:
        target.write(original)
write_back(settings)
EOF
        if (( claude_failed )); then
            echo "  Les réglages de Claude Code n'ont pas été modifiés. Le chat verra quand même les"
            echo "  sessions par le registre ; relancez install.sh une fois les réglages réparés."
        fi
    else
        say "Réglages de Claude Code introuvables ($settings) : étape sautée."
    fi
fi

if (( with_gnome )) && command -v gsettings >/dev/null; then
    say "Activation dans GNOME"
    was_disabled=$(gsettings get org.gnome.shell disable-user-extensions)
    (( dry )) || [[ -f $config/install-state ]] || printf 'disable-user-extensions=%s\n' "$was_disabled" > "$config/install-state"
    enabled=$(gsettings get org.gnome.shell enabled-extensions)
    if [[ $enabled != *"'$uuid'"* ]]; then
        run gsettings set org.gnome.shell enabled-extensions "$(list_edit "$enabled" add)"
    fi
    # Une désactivation passée (gnome-extensions disable) l'emporterait sur l'activation.
    disabled=$(gsettings get org.gnome.shell disabled-extensions)
    if [[ $disabled == *"'$uuid'"* ]]; then
        run gsettings set org.gnome.shell disabled-extensions "$(list_edit "$disabled" remove)"
    fi
    if [[ $was_disabled == true ]]; then
        echo "  les extensions d'utilisateur étaient coupées : elles sont réautorisées."
        echo "  (aucune autre extension d'utilisateur n'est installée ; uninstall.sh remet ce réglage.)"
        run gsettings set org.gnome.shell disable-user-extensions false
    fi
fi

cat <<EOF

Installation terminée.
  → Fermez puis rouvrez votre session : le chat apparaît en bas à droite de l'écran.
  → « chat-meme etat » dit ce qu'il voit ; « chat-meme stop » l'arrête tout de suite.
  → Les sessions Claude Code déjà ouvertes sont vues par le registre ; leurs
    événements détaillés arrivent dès que Claude Code relit ses réglages.
EOF
