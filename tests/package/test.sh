#!/bin/bash
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/pacha-package.XXXXXX")
trap 'rm -rf "$work"' EXIT

total=0
failed=0
check() {
    total=$((total + 1))
    if ! eval "$2"; then
        failed=$((failed + 1))
        echo "FAILED  $1"
    fi
}

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
if [[ $# -ge 1 ]]; then
    package=$1
    whole=1
else
    built="$root/target/debug/pacha"
    [[ -x $built ]] || { echo "Program missing: $built (build it first)." >&2; exit 2; }
    PACHA_BINARY="$built" PACHA_PACKAGE_OUT="$work/output" "$root/tools/package-deb.sh" > "$work/build.log" 2>&1
    code=$?
    check "the package builds" '[[ $code -eq 0 ]]'
    [[ $code -eq 0 ]] || { cat "$work/build.log"; echo "$((total - failed))/$total checks passed"; exit 1; }
    package="$work/output/pacha_${version}_amd64.deb"
    whole=0
fi
check "the package has the expected name" '[[ -f $package && $(basename "$package") == pacha_${version}_amd64.deb ]]'

files="$work/files"
meta="$work/control"
dpkg-deb -x "$package" "$files"
dpkg-deb -e "$package" "$meta"

mode() { stat -c %a "$1" 2>/dev/null; }
check "the program is in /usr/bin, executable" '[[ $(mode "$files/usr/bin/pacha") == 755 ]]'
menu="$files/usr/share/applications/pacha.desktop"
check "the menu entry is there" '[[ $(mode "$menu") == 644 ]]'
check "it starts the program without a terminal" \
    'grep -q "^Exec=pacha" "$menu" && grep -qx "Terminal=false" "$menu" && grep -qx "Icon=pacha" "$menu"'
check "a click on it starts the cat again, even after \"pacha stop\"" 'grep -qx "Exec=pacha start" "$menu"'
check "it goes under utilities" 'grep -qx "Categories=Utility;" "$menu"'
check "it speaks English, French and Japanese" \
    'grep -qx "Comment=The cat that watches over your Claude Code sessions" "$menu" && grep -qx "Comment\[fr\]=Le chat qui veille sur les sessions de Claude Code" "$menu" && grep -q "^Comment\[ja\]=" "$menu" && grep -q "^GenericName\[ja\]=" "$menu" && grep -q "^GenericName\[fr\]=Chat de bureau$" "$menu"'
check "it carries the application name, Pacha" 'grep -qx "Name=Pacha" "$menu"'
if command -v desktop-file-validate > /dev/null; then
    check "the menu entry is valid" 'desktop-file-validate "$menu"'
fi
icons="$files/usr/share/icons/hicolor"
check "the vector icon is there" '[[ -s $icons/scalable/apps/pacha.svg ]]'
check "and its images at 48, 128 and 256" \
    '[[ -s $icons/48x48/apps/pacha.png && -s $icons/128x128/apps/pacha.png && -s $icons/256x256/apps/pacha.png ]]'
copyright="$files/usr/share/doc/pacha/copyright"
check "the sound sources are included" '[[ -s $copyright ]] && grep -q "CC0" "$copyright"'
check "Pacha's own licence comes first" '[[ $(<"$copyright") == *"$(<"$root/LICENSE")"*CC0* ]]'
check "and it covers the cat's drawing too" '! grep -qi -e "meme" -e "not covered by this licence" "$copyright"'
crates=$(cd "$root" && "${CARGO:-$HOME/.cargo/bin/cargo}" tree -p pacha -e normal,no-proc-macro --prefix none \
    --format '{p}' --locked --offline 2>/dev/null | awk '$3 !~ /^\(\// {print $1, substr($2, 2)}' | sort -u)
unlisted() { while read -r name number; do grep -q "^$name $number: " "$copyright" || echo "$name"; done <<< "$crates"; }
check "every crate built into the program is listed with its licence" '[[ $(wc -l <<< "$crates") -gt 100 && -z $(unlisted) ]]'
check "the Apache licence is given whole" \
    'grep -q "Version 2.0, January 2004" "$copyright" && grep -q "END OF TERMS AND CONDITIONS" "$copyright"'
check "QuickJS is no longer compiled into the program" '! grep -q "Fabrice Bellard" "$copyright"'
check "the fonts drawn by the program come with their licences" \
    'grep -q "UBUNTU FONT LICENCE Version 1.0" "$copyright" && grep -q "SIL OPEN FONT LICENSE" "$copyright" && grep -q "BITSTREAM VERA LICENSE" "$copyright" && grep -q "Copyright 2013 Google Inc." "$copyright"'
check "the emoji fonts are listed, the MIT licence of the second one too" \
    'grep -q "^NotoEmoji-Regular.ttf in epaint_default_fonts " "$copyright" && grep -q "^emoji-icon-font.ttf in epaint_default_fonts " "$copyright" && grep -q "^--- .*(fonts/emoji-icon-font-mit-license.txt)" "$copyright"'
check "every file belongs to root" '[[ -z $(dpkg-deb -c "$package" | awk "\$2 != \"root/root\"") ]]'

autostart="$files/etc/xdg/autostart/pacha.desktop"
check "the autostart entry is set for everyone" '[[ $(mode "$autostart") == 644 ]]'
check "it starts /usr/bin/pacha, and nothing if it was removed" \
    'grep -qx "Exec=/usr/bin/pacha" "$autostart" && grep -qx "TryExec=/usr/bin/pacha" "$autostart"'
check "the autostart entry also carries the name Pacha" 'grep -qx "Name=Pacha" "$autostart"'
check "and speaks the three languages" 'grep -q "^Comment\[fr\]=" "$autostart" && grep -q "^Comment\[ja\]=" "$autostart"'
check "it is active, out of the menu" \
    'grep -qx "X-GNOME-Autostart-enabled=true" "$autostart" && grep -qx "NoDisplay=true" "$autostart"'
check "it is declared as a configuration file" 'grep -qx "/etc/xdg/autostart/pacha.desktop" "$meta/conffiles"'

field() { sed -n "s/^$1: //p" "$meta/control"; }
check "Package: pacha" '[[ $(field Package) == pacha ]]'
check "Version: the one from Cargo.toml ($version)" '[[ $(field Version) == "$version" ]]'
check "Architecture: amd64" '[[ $(field Architecture) == amd64 ]]'
check "Maintainer without a personal name or address" '[[ $(field Maintainer) == "pacha <pacha@localhost>" ]]'
check "Depends lists the C library and the display" \
    '[[ $(field Depends) == *libc6* && $(field Depends) == *libegl1* && $(field Depends) == *libxkbcommon0* ]]'
glibc=$(LC_ALL=C objdump -T "$files/usr/bin/pacha" | awk '$2 != "w" && match($0, /GLIBC_[0-9.]+/) {print substr($0, RSTART + 6, RLENGTH - 6)}' | sort -uV | tail -1)
check "Depends asks for the glibc the program needs" \
    '[[ -n $glibc && ", $(field Depends)," == *", libc6 (>= $glibc),"* ]]'
check "Recommends offers a sound player" '[[ $(field Recommends) == *pipewire-bin* ]]'
check "Installed-Size is given" '[[ $(field Installed-Size) =~ ^[0-9]+$ ]]'
check "no install script" \
    '[[ ! -e $meta/preinst && ! -e $meta/postinst && ! -e $meta/prerm && ! -e $meta/postrm ]]'

personal() { grep -rIl -e "$HOME" -e "/home/" "$@" 2>/dev/null; }
check "no personal path in the text files" '[[ -z $(personal "$files" "$meta") ]]'
if (( whole )); then
    check "nor in the program" '! strings "$files/usr/bin/pacha" | grep -q -e "$HOME" -e "/home/"'
else
    echo "(debug build: its build paths are not checked)"
fi

echo "$((total - failed))/$total checks passed"
(( failed == 0 ))
