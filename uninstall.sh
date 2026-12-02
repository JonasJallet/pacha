#!/bin/bash
# Désinstalle le chat-meme : défait ce qu'install.sh a fait.
#   - retire l'extension de la liste des extensions actives de GNOME (le chat
#     disparaît tout de suite) et remet le réglage des extensions d'utilisateur
#     comme il était ;
#   - retire les scripts d'événement des réglages de Claude Code et remet la
#     commande de barre d'état d'origine (sauvegarde des réglages avant) ;
#   - supprime l'extension, les scripts et la commande.
# Les préférences (~/.config/chat-meme) sont gardées, sauf avec --purge.
# Options : --no-claude, --no-gnome, --purge.
set -euo pipefail

uuid="chat-meme@jonas.local"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
config="${XDG_CONFIG_HOME:-$HOME/.config}/chat-meme"
extension="$data/gnome-shell/extensions/$uuid"
lib="$data/chat-meme"
claude="${CLAUDE_CONFIG_DIR:-$HOME/.claude}"
settings="$claude/settings.json"

with_claude=1
with_gnome=1
purge=0
for arg in "$@"; do
    case "$arg" in
        --no-claude) with_claude=0 ;;
        --no-gnome) with_gnome=0 ;;
        --purge) purge=1 ;;
        -h|--help) sed -n '2,/^[^#]/{/^#/p}' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "Option inconnue : $arg" >&2; exit 2 ;;
    esac
done

say() { echo "• $*"; }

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

# GNOME d'abord : quoi qu'il arrive ensuite, le chat n'est plus à l'écran.
if (( with_gnome )) && command -v gsettings >/dev/null; then
    say "GNOME"
    enabled=$(gsettings get org.gnome.shell enabled-extensions)
    if [[ $enabled == *"'$uuid'"* ]]; then
        gsettings set org.gnome.shell enabled-extensions "$(list_edit "$enabled" remove)"
        echo "  extension retirée de la liste des extensions actives : le chat disparaît tout de suite"
    fi
    disabled=$(gsettings get org.gnome.shell disabled-extensions)
    if [[ $disabled == *"'$uuid'"* ]]; then
        gsettings set org.gnome.shell disabled-extensions "$(list_edit "$disabled" remove)"
    fi
    if [[ -f $config/install-state ]] && grep -q 'disable-user-extensions=true' "$config/install-state"; then
        gsettings set org.gnome.shell disable-user-extensions true
        echo "  extensions d'utilisateur de nouveau coupées, comme avant l'installation"
    fi
    rm -f "$config/install-state"
fi

claude_failed=0
if (( with_claude )) && [[ -f $settings ]]; then
    say "Réglages de Claude Code"
    python3 -I - "$settings" "$config" <<'EOF' || claude_failed=1
import glob, json, os, shutil, stat, sys, time

path, config_dir = sys.argv[1], sys.argv[2]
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

def is_ours(hook):
    return isinstance(hook, dict) and 'chat-meme/hooks/event.sh' in str(hook.get('command') or '')

with open(real, encoding='utf-8-sig') as source:
    raw = source.read()
settings = json.loads(raw) if raw.strip() else {}
if not isinstance(settings, dict):
    raise SystemExit("  réglages inattendus (pas un objet JSON) : rien n'est modifié.")
changed = False

hooks = settings.get('hooks')
if isinstance(hooks, dict):
    for event in list(hooks):
        groups = hooks[event]
        if not isinstance(groups, list):
            continue
        kept = []
        for group in groups:
            # Ce qui a une forme inattendue est gardé tel quel.
            if not isinstance(group, dict) or not isinstance(group.get('hooks'), list):
                kept.append(group)
                continue
            others = [hook for hook in group['hooks'] if not is_ours(hook)]
            if len(others) != len(group['hooks']):
                changed = True
            if others:
                kept.append({**group, 'hooks': others})
        if kept:
            hooks[event] = kept
        else:
            del hooks[event]

bar = settings.get('statusLine')
saved = os.path.join(config_dir, 'statusline-original')
if isinstance(bar, dict) and 'chat-meme/hooks/statusline.sh' in str(bar.get('command') or ''):
    original = None
    if os.path.exists(saved):
        with open(saved, encoding='utf-8') as source:
            original = source.read()
    else:
        original = original_from_backups()
    if original:
        settings['statusLine'] = {**bar, 'command': original}
        print("  barre d'état : commande d'origine remise")
        changed = True
    else:
        print("  barre d'état : commande d'origine introuvable. Elle reste enveloppée (et vide) ;")
        print("  pour la remettre : /claude-hud:setup dans Claude Code, puis relancez uninstall.sh.")

if changed:
    backup = backup_name('avant-retrait-chat-meme')
    shutil.copy2(real, backup)
    write_back(settings)
    print(f"  scripts d'événement retirés ; sauvegarde : {backup}")
    if os.path.exists(saved):
        os.remove(saved)
else:
    print('  rien à retirer')
EOF
    if (( claude_failed )); then
        echo "  Les réglages de Claude Code n'ont pas pu être remis en état : ils ne sont pas modifiés."
    fi
fi

say "Fichiers"
# Tant que les réglages de Claude Code appellent encore les scripts du chat, ils
# restent en place : les supprimer casserait la barre d'état et chaque session.
still_used=0
if [[ -f $settings ]] && grep -q 'chat-meme/hooks/' "$settings"; then
    still_used=1
fi
rm -rf "$extension"
[[ -L $HOME/.local/bin/chat-meme ]] && rm -f "$HOME/.local/bin/chat-meme"
rm -rf "${XDG_RUNTIME_DIR:-/run/user/$UID}/chat-meme" "${XDG_STATE_HOME:-$HOME/.local/state}/chat-meme"
if (( still_used )); then
    rm -rf "$lib/bin"
    echo "  les réglages de Claude Code appellent encore les scripts du chat :"
    echo "  $lib/hooks et la commande d'origine de la barre d'état sont gardés."
    if (( with_claude )); then
        echo "  Une fois les réglages réparés, relancez uninstall.sh pour finir."
    else
        echo "  Relancez uninstall.sh sans --no-claude pour finir."
    fi
else
    rm -rf "$lib"
    if (( purge )); then
        rm -rf "$config"
        echo "  préférences supprimées"
    else
        echo "  préférences gardées dans $config"
    fi
fi

echo
echo "Désinstallation terminée."
