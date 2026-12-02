#!/bin/bash
# Fabrique le paquet Debian / Ubuntu du chat : dist/pacha_<version>_<arch>.deb.
#
#   tools/paquet-deb.sh       compile la version à distribuer (par tools/cargo-borne.sh),
#                             puis fabrique le paquet
#
#   CHAT_MEME_BINARY          un programme déjà compilé, mis tel quel (rien n'est compilé)
#   CHAT_MEME_PAQUET_SORTIE   le dossier où poser le paquet (dist/ par défaut)
#
# Le paquet pose :
#   /usr/bin/pacha                          le programme
#   /usr/share/applications/pacha.desktop   l'entrée du menu des applications
#   /usr/share/icons/hicolor/…/pacha.*      l'icône, la tête du chat
#   /etc/xdg/autostart/pacha.desktop        le lancement avec la session, pour tout le
#                                               monde ; la page Réglages le désactive pour soi
#   /usr/share/doc/pacha/copyright          d'où viennent les sons
#   /usr/bin/chat-meme → pacha              l'ancien nom (jusqu'au 01/12/2026) : les réglages
#                                           de Claude Code qui l'appellent encore marchent
#                                           jusqu'à ce que le chat les rebranche
#                                           (natif/lib/src/passage.rs)
# Le paquet remplace celui de l'ancien nom (chat-meme).
# Aucun script ne s'exécute à l'installation : rien n'est écrit dans les dossiers personnels.
#
# Installer :  sudo apt install ./dist/pacha_<version>_amd64.deb
#              (à la place de chat-meme, sur une machine qui l'avait : puis sudo apt purge
#              chat-meme, qui efface l'entrée de démarrage que l'ancien paquet laisse)
# Retirer :    pacha uninstall (le chat quitte les réglages de Claude Code), PUIS
#              sudo apt remove pacha ; dans l'autre ordre, Claude Code appellerait un
#              programme disparu.
set -euo pipefail
umask 022

here=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/natif/Cargo.toml" | head -1)
[[ -n $version ]] || { echo "Version introuvable dans natif/Cargo.toml." >&2; exit 1; }
architecture=$(dpkg --print-architecture)
out="${CHAT_MEME_PAQUET_SORTIE:-$here/dist}"

binary="${CHAT_MEME_BINARY:-}"
if [[ -z $binary ]]; then
    # Les chemins de compilation restent dans les messages d'erreur du programme (Rust,
    # et le C de QuickJS) : le dossier personnel y est remplacé par /build. Dossier cible
    # à part, pour ne pas défaire la compilation habituelle (d'autres options, tout serait
    # recompilé).
    target="$here/natif/target/paquet"
    CARGO_TARGET_DIR="$target" RUSTFLAGS="--remap-path-prefix=$HOME=/build" CFLAGS="-ffile-prefix-map=$HOME=/build" \
        "$here/tools/cargo-borne.sh" build --release -p pacha
    binary="$target/release/pacha"
fi
[[ -x $binary ]] || { echo "Programme absent : $binary." >&2; exit 1; }

stage=$(mktemp -d "${TMPDIR:-/tmp}/pacha-deb.XXXXXX")
trap 'rm -rf "$stage"' EXIT
root="$stage/pacha"
mkdir -p "$root"

# ── le programme, le menu, l'icône ──────────────────────────────────────────
install -D -m 755 "$binary" "$root/usr/bin/pacha"
ln -s pacha "$root/usr/bin/chat-meme"

install -d "$root/usr/share/applications"
cat > "$root/usr/share/applications/pacha.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Pacha
GenericName=Desktop cat
GenericName[fr]=Chat de bureau
GenericName[ja]=デスクトップの猫
Comment=The cat that watches over your Claude Code sessions
Comment[fr]=Le chat qui veille sur les sessions de Claude Code
Comment[ja]=Claude Code のセッションを見守る猫
Exec=pacha
Icon=pacha
Terminal=false
Categories=Utility;
Keywords=Claude;chat;cat;
StartupNotify=false
EOF

python3 -I "$here/tools/dessine.py" icone "$stage/icone" > /dev/null
install -D -m 644 "$stage/icone/pacha.svg" "$root/usr/share/icons/hicolor/scalable/apps/pacha.svg"
for size in 48 128 256; do
    install -D -m 644 "$stage/icone/pacha-$size.png" "$root/usr/share/icons/hicolor/${size}x${size}/apps/pacha.png"
done

# ── le lancement avec la session ────────────────────────────────────────────
install -d "$root/etc/xdg/autostart"
cat > "$root/etc/xdg/autostart/pacha.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Pacha
Comment=The cat that watches over your Claude Code sessions
Comment[fr]=Le chat qui veille sur les sessions de Claude Code
Comment[ja]=Claude Code のセッションを見守る猫
Exec=/usr/bin/pacha
TryExec=/usr/bin/pacha
Icon=pacha
NoDisplay=true
X-GNOME-Autostart-enabled=true
EOF

# ── d'où viennent les sons ──────────────────────────────────────────────────
install -d "$root/usr/share/doc/pacha"
{
    echo "Pacha : le chat qui veille sur les sessions de Claude Code (paquet et commande : pacha)."
    echo
    cat "$here/data/sons/SOURCES.md"
} > "$root/usr/share/doc/pacha/copyright"
chmod 644 "$root"/usr/share/applications/*.desktop "$root"/etc/xdg/autostart/*.desktop "$root"/usr/share/doc/pacha/*

# ── les dépendances ─────────────────────────────────────────────────────────
# Celles que le programme lie (ldd), et celles qu'il charge à l'exécution pour
# l'affichage (OpenGL, Wayland, X11, clavier) : ldd ne les voit pas.
LOADED=(libEGL.so.1 libGL.so.1 libwayland-client.so.0 libwayland-egl.so.1 libxkbcommon.so.0
        libxkbcommon-x11.so.0 libX11.so.6 libX11-xcb.so.1 libXcursor.so.1 libXi.so.6 libXrender.so.1)
owner() {
    local path=$1 candidate
    for candidate in "$path" "$(readlink -f "$path")" "${path#/usr}" "/usr${path}"; do
        dpkg -S "$candidate" 2> /dev/null | head -1 | cut -d: -f1 && return 0
    done
    return 1
}
paths=$(ldd "$binary" | awk '$2 == "=>" && $3 ~ /^\// {print $3}')
for name in "${LOADED[@]}"; do
    found=$(ldconfig -p | awk -v name="$name" '$1 == name && /x86-64|x32|64bit/ {print $NF; exit}')
    [[ -n $found ]] || found=$(ldconfig -p | awk -v name="$name" '$1 == name {print $NF; exit}')
    [[ -n $found ]] || { echo "Bibliothèque introuvable sur cette machine : $name." >&2; exit 1; }
    paths+=$'\n'"$found"
done
packages=()
while read -r path; do
    [[ -n $path ]] || continue
    package=$(owner "$path") || { echo "Aucun paquet ne fournit $path." >&2; exit 1; }
    packages+=("$package")
done <<< "$paths"
depends=$(printf '%s\n' "${packages[@]}" | sort -u | paste -sd, | sed 's/,/, /g')

# ── le contrôle ─────────────────────────────────────────────────────────────
size=$(du -sk "$root" | cut -f1)
install -d "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: pacha
Version: $version
Architecture: $architecture
Maintainer: pacha <pacha@localhost>
Conflicts: chat-meme
Replaces: chat-meme
Installed-Size: $size
Depends: $depends
Recommends: pipewire-bin | pulseaudio-utils
Section: utils
Priority: optional
Description: Pacha, le chat qui veille sur les sessions de Claude Code
 Un chat assis au bord de l'écran annonce par des bulles l'état des sessions
 de Claude Code : permission attendue, fin de tour, quota, contexte.
 Il se lance avec la session ; la page Réglages le désactive pour soi.
EOF
echo "/etc/xdg/autostart/pacha.desktop" > "$root/DEBIAN/conffiles"
chmod 644 "$root/DEBIAN/control" "$root/DEBIAN/conffiles"

mkdir -p "$out"
package="$out/pacha_${version}_${architecture}.deb"
dpkg-deb --build --root-owner-group "$root" "$package" > /dev/null
echo "$package"
echo "Dépend de : $depends"
