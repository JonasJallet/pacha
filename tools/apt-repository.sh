#!/bin/bash
set -euo pipefail
umask 022

here=$(cd "$(dirname "$0")/.." && pwd)
[[ $# -eq 2 ]] || { echo "Usage: PACHA_APT_KEY=<secret key> tools/apt-repository.sh PACKAGE FOLDER" >&2; exit 2; }
package=$(realpath "$1")
out=$(realpath -m "$2")
public=$(realpath -m "${PACHA_APT_PUBLIC:-$here/data/apt/pacha.asc}")
url="${PACHA_APT_URL:-https://jonasjallet.github.io/pacha}"

for tool in apt-ftparchive dpkg-deb gpg gpgv; do
    command -v "$tool" > /dev/null || { echo "Missing: $tool (sudo apt install apt-utils gpg gpgv)." >&2; exit 1; }
done
[[ -n ${PACHA_APT_KEY:-} ]] || { echo "PACHA_APT_KEY must hold the secret key that signs the repository." >&2; exit 1; }
[[ -f $public ]] || { echo "Public key missing: $public." >&2; exit 1; }
[[ ! -e $out ]] || { echo "$out already exists." >&2; exit 1; }
name=$(dpkg-deb --field "$package" Package)
version=$(dpkg-deb --field "$package" Version)
architecture=$(dpkg-deb --field "$package" Architecture)
[[ $name == pacha && $architecture == amd64 ]] || { echo "$package holds $name ($architecture), not pacha (amd64)." >&2; exit 1; }

work=$(mktemp -d "${TMPDIR:-/tmp}/pacha-apt-repository.XXXXXX")
export GNUPGHOME="$work/keys"
trap 'gpgconf --kill gpg-agent 2> /dev/null || true; rm -rf "$work"' EXIT
mkdir -m 700 "$GNUPGHOME"
gpg --batch --quiet --import <<< "$PACHA_APT_KEY"
unset PACHA_APT_KEY
gpg --batch --quiet --dearmor --output "$work/public.gpg" < "$public"

site="$work/site"
index="dists/stable/main/binary-amd64"
install -D -m 644 "$package" "$site/apt/pool/main/p/pacha/pacha_${version}_amd64.deb"
mkdir -p "$site/apt/$index"
cd "$site/apt"
sha256=(-o APT::FTPArchive::MD5=false -o APT::FTPArchive::SHA1=false -o APT::FTPArchive::SHA512=false)
apt-ftparchive "${sha256[@]}" --arch amd64 packages pool > "$index/Packages"
gzip -9nk "$index/Packages"
apt-ftparchive "${sha256[@]}" \
    -o APT::FTPArchive::Release::Origin=Pacha \
    -o APT::FTPArchive::Release::Label=Pacha \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o APT::FTPArchive::Release::Components=main \
    -o APT::FTPArchive::Release::Architectures=amd64 \
    -o APT::FTPArchive::Release::Acquire-By-Hash=yes \
    release dists/stable > "$work/Release"
mkdir -p "$index/by-hash/SHA256"
for file in "$index/Packages" "$index/Packages.gz"; do
    cp "$file" "$index/by-hash/SHA256/$(sha256sum "$file" | cut -d' ' -f1)"
done
gpg --batch --quiet --digest-algo SHA512 --clearsign --output dists/stable/InRelease "$work/Release"
gpgv --quiet --keyring "$work/public.gpg" dists/stable/InRelease 2> "$work/gpgv.log" || {
    cat "$work/gpgv.log" >&2
    echo "PACHA_APT_KEY is not the secret half of $public." >&2
    exit 1
}

{
    printf '%s\n' "Types: deb" "URIs: $url/apt" "Suites: stable" "Components: main" "Architectures: amd64" "Signed-By:"
    sed 's/^$/./; s/^/ /' "$public"
} > "$site/pacha.sources"
cat > "$site/index.html" <<'HTML'
<!DOCTYPE html>
<html lang="en">
<meta charset="utf-8">
<title>Pacha</title>
<meta http-equiv="refresh" content="0; url=https://github.com/JonasJallet/pacha#install">
<p><a href="https://github.com/JonasJallet/pacha#install">Install Pacha</a></p>
</html>
HTML
chmod 644 dists/stable/InRelease

mkdir -p "$(dirname "$out")"
mv "$site" "$out"
echo "$out: pacha $version"
