#!/bin/bash
# Essaie le paquet .deb sans l'installer : il est décompressé dans un dossier à part, et
# l'on regarde ce qu'il poserait sur la machine.
#
#   tests/paquet/test.sh                   fabrique un paquet avec le programme de mise au
#                                          point (rien n'est compilé), puis le contrôle
#   tests/paquet/test.sh pacha_….deb   contrôle un paquet déjà fait (celui à distribuer),
#                                          programme compris
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/pacha-paquet.XXXXXX")
trap 'rm -rf "$work"' EXIT

total=0
failed=0
check() {
    total=$((total + 1))
    if ! eval "$2"; then
        failed=$((failed + 1))
        echo "ÉCHEC  $1"
    fi
}

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/natif/Cargo.toml" | head -1)
if [[ $# -ge 1 ]]; then
    package=$1
    whole=1
else
    built="$root/natif/target/debug/pacha"
    [[ -x $built ]] || { echo "Programme absent : $built (compilez-le d'abord)." >&2; exit 2; }
    CHAT_MEME_BINARY="$built" CHAT_MEME_PAQUET_SORTIE="$work/sortie" "$root/tools/paquet-deb.sh" > "$work/fabrication.log" 2>&1
    code=$?
    check "le paquet se fabrique" '[[ $code -eq 0 ]]'
    [[ $code -eq 0 ]] || { cat "$work/fabrication.log"; echo "$((total - failed))/$total contrôles réussis"; exit 1; }
    package="$work/sortie/pacha_${version}_amd64.deb"
    whole=0
fi
check "le paquet porte le nom attendu" '[[ -f $package && $(basename "$package") == pacha_${version}_amd64.deb ]]'

files="$work/fichiers"
meta="$work/controle"
dpkg-deb -x "$package" "$files"
dpkg-deb -e "$package" "$meta"

# ── fichiers et droits ──────────────────────────────────────────────────────
mode() { stat -c %a "$1" 2>/dev/null; }
check "le programme est dans /usr/bin, exécutable" '[[ $(mode "$files/usr/bin/pacha") == 755 ]]'
menu="$files/usr/share/applications/pacha.desktop"
check "l'entrée de menu est là" '[[ $(mode "$menu") == 644 ]]'
check "elle lance le programme sans terminal" \
    'grep -qx "Exec=pacha" "$menu" && grep -qx "Terminal=false" "$menu" && grep -qx "Icon=pacha" "$menu"'
check "elle se range dans les utilitaires" 'grep -qx "Categories=Utility;" "$menu"'
check "elle se dit en anglais, en français et en japonais" \
    'grep -qx "Comment=The cat that watches over your Claude Code sessions" "$menu" && grep -qx "Comment\[fr\]=Le chat qui veille sur les sessions de Claude Code" "$menu" && grep -q "^Comment\[ja\]=" "$menu" && grep -q "^GenericName\[ja\]=" "$menu" && grep -q "^GenericName\[fr\]=Chat de bureau$" "$menu"'
check "elle porte le nom de l'application, Pacha" 'grep -qx "Name=Pacha" "$menu"'
if command -v desktop-file-validate > /dev/null; then
    check "l'entrée de menu est valide" 'desktop-file-validate "$menu"'
fi
icons="$files/usr/share/icons/hicolor"
check "l'icône vectorielle est là" '[[ -s $icons/scalable/apps/pacha.svg ]]'
check "et ses images en 48, 128 et 256" \
    '[[ -s $icons/48x48/apps/pacha.png && -s $icons/128x128/apps/pacha.png && -s $icons/256x256/apps/pacha.png ]]'
check "les sources des sons sont jointes" '[[ -s $files/usr/share/doc/pacha/copyright ]] && grep -q "CC0" "$files/usr/share/doc/pacha/copyright"'
check "l'ancien nom renvoie au programme (lien chat-meme → pacha)" '[[ -L $files/usr/bin/chat-meme && $(readlink "$files/usr/bin/chat-meme") == pacha ]]'
check "tous les fichiers appartiennent à root" '[[ -z $(dpkg-deb -c "$package" | awk "\$2 != \"root/root\"") ]]'

# ── démarrage avec le PC ────────────────────────────────────────────────────
autostart="$files/etc/xdg/autostart/pacha.desktop"
check "l'entrée de démarrage est posée pour tout le monde" '[[ $(mode "$autostart") == 644 ]]'
check "elle lance /usr/bin/pacha, et rien s'il a été retiré" \
    'grep -qx "Exec=/usr/bin/pacha" "$autostart" && grep -qx "TryExec=/usr/bin/pacha" "$autostart"'
check "l'entrée de démarrage porte aussi le nom Pacha" 'grep -qx "Name=Pacha" "$autostart"'
check "et se dit dans les trois langues" 'grep -q "^Comment\[fr\]=" "$autostart" && grep -q "^Comment\[ja\]=" "$autostart"'
check "elle est active, hors du menu" \
    'grep -qx "X-GNOME-Autostart-enabled=true" "$autostart" && grep -qx "NoDisplay=true" "$autostart"'
check "elle est déclarée comme fichier de configuration" 'grep -qx "/etc/xdg/autostart/pacha.desktop" "$meta/conffiles"'

# ── contrôle ────────────────────────────────────────────────────────────────
field() { sed -n "s/^$1: //p" "$meta/control"; }
check "Package : pacha" '[[ $(field Package) == pacha ]]'
check "Version : celle de natif/Cargo.toml ($version)" '[[ $(field Version) == "$version" ]]'
check "Architecture : amd64" '[[ $(field Architecture) == amd64 ]]'
check "Maintainer sans nom ni adresse personnels" '[[ $(field Maintainer) == "pacha <pacha@localhost>" ]]'
check "il remplace le paquet de l'ancien nom" '[[ $(field Conflicts) == chat-meme && $(field Replaces) == chat-meme ]]'
check "Depends cite la bibliothèque C et l'affichage" \
    '[[ $(field Depends) == *libc6* && $(field Depends) == *libegl1* && $(field Depends) == *libxkbcommon0* ]]'
check "Recommends propose un lecteur de sons" '[[ $(field Recommends) == *pipewire-bin* ]]'
check "Installed-Size est donné" '[[ $(field Installed-Size) =~ ^[0-9]+$ ]]'
check "aucun script d'installation" \
    '[[ ! -e $meta/preinst && ! -e $meta/postinst && ! -e $meta/prerm && ! -e $meta/postrm ]]'

# ── rien de personnel ───────────────────────────────────────────────────────
personal() { grep -rIl -e "$HOME" -e "/home/" "$@" 2>/dev/null; }
check "aucun chemin personnel dans les fichiers texte" '[[ -z $(personal "$files" "$meta") ]]'
if (( whole )); then
    check "ni dans le programme" '! strings "$files/usr/bin/pacha" | grep -q -e "$HOME" -e "/home/"'
else
    echo "(programme de mise au point : ses chemins de compilation ne sont pas contrôlés)"
fi

echo "$((total - failed))/$total contrôles réussis"
(( failed == 0 ))
