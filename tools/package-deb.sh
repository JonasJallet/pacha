#!/bin/bash
set -euo pipefail
umask 022

here=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/Cargo.toml" | head -1)
[[ -n $version ]] || { echo "No version found in Cargo.toml." >&2; exit 1; }
architecture=$(dpkg --print-architecture)
out="${PACHA_PACKAGE_OUT:-$here/dist}"

binary="${PACHA_BINARY:-}"
missing=()
[[ -n $binary ]] || command -v cc > /dev/null || missing+=(build-essential)
command -v objdump > /dev/null || missing+=(binutils)
python3 -I -c 'import PIL.Image' 2> /dev/null || missing+=(python3-pil)
reads_svg='imports.gi.GdkPixbuf.Pixbuf.get_formats().some(format => format.get_mime_types().includes("image/svg+xml"))'
gjs -c "if (!$reads_svg) throw new Error()" 2> /dev/null || missing+=(gjs gir1.2-gdkpixbuf-2.0 librsvg2-common)
(( ${#missing[@]} == 0 )) || {
    echo "The package cannot be built yet. Install what is missing: sudo apt install ${missing[*]}" >&2
    exit 1
}

if [[ -z $binary ]]; then
    target="$here/target/package"
    CARGO_TARGET_DIR="$target" RUSTFLAGS="--remap-path-prefix=$HOME=/build" CFLAGS="-ffile-prefix-map=$HOME=/build" \
        "$here/tools/cargo-capped.sh" build --release -p pacha
    binary="$target/release/pacha"
fi
[[ -x $binary ]] || { echo "Program missing: $binary." >&2; exit 1; }

stage=$(mktemp -d "${TMPDIR:-/tmp}/pacha-deb.XXXXXX")
trap 'rm -rf "$stage"' EXIT
root="$stage/pacha"
mkdir -p "$root"

install -D -m 755 "$binary" "$root/usr/bin/pacha"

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
Exec=pacha start
Icon=pacha
Terminal=false
Categories=Utility;
Keywords=Claude;cat;
Keywords[fr]=Claude;chat;
StartupNotify=false
EOF

python3 -I "$here/tools/draw.py" icon "$stage/icon" > /dev/null
install -D -m 644 "$stage/icon/pacha.svg" "$root/usr/share/icons/hicolor/scalable/apps/pacha.svg"
for size in 48 128 256; do
    install -D -m 644 "$stage/icon/pacha-$size.png" "$root/usr/share/icons/hicolor/${size}x${size}/apps/pacha.png"
done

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

install -d "$root/usr/share/doc/pacha"
{
    echo "Pacha: the cat that watches over your Claude Code sessions (package and command: pacha)."
    echo
    cat "$here/LICENSE"
    echo
    echo "The cat is drawn after a meme that belongs to its author: its look is not covered by this licence."
    echo
    cat "$here/data/sounds/SOURCES.md"
    echo
    python3 -I "$here/tools/notices.py" "$here"
} > "$root/usr/share/doc/pacha/copyright"
chmod 644 "$root"/usr/share/applications/*.desktop "$root"/etc/xdg/autostart/*.desktop "$root"/usr/share/doc/pacha/*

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
    [[ -n $found ]] || { echo "Library not found on this machine: $name." >&2; exit 1; }
    paths+=$'\n'"$found"
done
packages=()
while read -r path; do
    [[ -n $path ]] || continue
    package=$(owner "$path") || { echo "No package provides $path." >&2; exit 1; }
    packages+=("$package")
done <<< "$paths"
glibc=$(LC_ALL=C objdump -p "$binary" | awk '$2 == "0x00" && $4 ~ /^GLIBC_[0-9.]+$/ {print substr($4, 7)}' | sort -uV | tail -1)
[[ -n $glibc ]] || { echo "The glibc that $binary needs could not be read." >&2; exit 1; }
depends=$(printf '%s\n' "${packages[@]}" | sort -u | sed "s/^libc6$/libc6 (>= $glibc)/" | paste -sd, | sed 's/,/, /g')

size=$(du -sk "$root" | cut -f1)
install -d "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: pacha
Version: $version
Architecture: $architecture
Maintainer: pacha <pacha@localhost>
Installed-Size: $size
Depends: $depends
Recommends: pipewire-bin | pulseaudio-utils
Section: utils
Priority: optional
Description: Pacha, the cat that watches over your Claude Code sessions
 A cat sitting at the edge of the screen tells, in bubbles, how your Claude
 Code sessions are doing: permission awaited, end of turn, quota, context.
 It starts with the session, the Settings page turns that off for you alone.
EOF
echo "/etc/xdg/autostart/pacha.desktop" > "$root/DEBIAN/conffiles"
chmod 644 "$root/DEBIAN/control" "$root/DEBIAN/conffiles"

mkdir -p "$out"
package="$out/pacha_${version}_${architecture}.deb"
dpkg-deb --build --root-owner-group "$root" "$package" > /dev/null
echo "$package"
echo "Depends: $depends"
