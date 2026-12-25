#!/bin/bash
set -u
umask 022
export LC_ALL=C

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/pacha-apt.XXXXXX")
server=
cleanup() {
    [[ -z $server ]] || kill "$server" 2> /dev/null
    rm -rf "$work"
}
trap cleanup EXIT

for tool in apt-ftparchive apt-get dpkg-deb gpg gpgv python3; do
    command -v "$tool" > /dev/null || { echo "Missing: $tool (sudo apt install apt-utils gpg gpgv python3)." >&2; exit 2; }
done

total=0
failed=0
check() {
    total=$((total + 1))
    if ! eval "$2"; then
        failed=$((failed + 1))
        echo "FAILED  $1"
    fi
}

make_key() {
    mkdir -m 700 "$work/$1"
    export GNUPGHOME="$work/$1"
    gpg --batch --quiet --passphrase '' --quick-generate-key "Pacha test $1" ed25519 sign never 2> /dev/null
    gpg --batch --armor --export-secret-keys > "$work/$1.key"
    gpg --batch --armor --export > "$work/$1.asc"
    gpgconf --kill gpg-agent
    unset GNUPGHOME
}

make_package() {
    local name=$1 version=$2 tree="$work/tree-$1-$2"
    mkdir -p "$tree/DEBIAN" "$tree/usr/share/doc/$name"
    echo "$name $version" > "$tree/usr/share/doc/$name/readme"
    printf '%s\n' "Package: $name" "Version: $version" "Architecture: amd64" "Maintainer: pacha <pacha@localhost>" \
        "Description: test of the repository" > "$tree/DEBIAN/control"
    dpkg-deb --build --root-owner-group "$tree" "$work/${name}_${version}_amd64.deb" > /dev/null
}

publish() {
    PACHA_APT_KEY=$(cat "$work/$2.key" 2> /dev/null) PACHA_APT_PUBLIC="$work/$3.asc" PACHA_APT_URL="$address" \
        "$root/tools/apt-repository.sh" "$1" "$4" > "$work/publish.log" 2>&1
}

show() { ln -sfn "$1" "$work/served"; }

new_client() {
    client="$work/client-$1"
    mkdir -p "$client"/etc/apt/{apt.conf.d,sources.list.d,preferences.d,trusted.gpg.d} \
        "$client"/var/{lib/apt/lists/partial,lib/dpkg,cache/apt/archives/partial}
    printf '%s' "${2:-}" > "$client/var/lib/dpkg/status"
    cat > "$client/apt.conf" <<CONF
Dir "$client";
Dir::State::status "$client/var/lib/dpkg/status";
APT::Architecture "amd64";
APT::Architectures { "amd64"; };
CONF
    cp "$work/served/pacha.sources" "$client/etc/apt/sources.list.d/pacha.sources"
}
as_client() { (cd "$client" && APT_CONFIG="$client/apt.conf" "$@" > "$client/log" 2>&1); }
candidate() { as_client apt-cache policy pacha; sed -n 's/^ *Candidate: //p' "$client/log"; }

make_key owner
make_key stranger
make_package pacha 1.0
make_package pacha 2.0
make_package other 1.0

mkdir "$work/empty"
show "$work/empty"
python3 -I -u -m http.server --bind 127.0.0.1 --directory "$work/served" 0 > "$work/server.log" 2>&1 &
server=$!
for _ in {1..50}; do
    port=$(sed -n 's/^Serving HTTP on .* port \([0-9]*\) .*/\1/p' "$work/server.log")
    [[ -z $port ]] || break
    sleep 0.1
done
[[ -n $port ]] || { echo "The test server did not start." >&2; exit 2; }
address="http://127.0.0.1:$port"

first="$work/pacha_1.0_amd64.deb"
second="$work/pacha_2.0_amd64.deb"
one="$work/one"
two="$work/two"

publish "$first" owner owner "$one"
code=$?
check "the repository is made" '[[ $code -eq 0 ]]'
[[ $code -eq 0 ]] || { cat "$work/publish.log"; echo "$((total - failed))/$total checks passed"; exit 1; }
check "the package is in it, unchanged" 'cmp -s "$first" "$one/apt/pool/main/p/pacha/pacha_1.0_amd64.deb"'
check "everyone can read it" '[[ -z $(find "$one" ! -perm -o=r) && -z $(find "$one" -type d ! -perm -o=x) ]]'
check "the front page leads to the README" 'grep -q "https://github.com/JonasJallet/pacha#install" "$one/index.html"'
check "neither MD5 nor SHA-1 is used" '! grep -rqiE "^(MD5Sum|SHA1):" "$one/apt/dists"'
check "the secret key is not in it" '! grep -rq "PRIVATE KEY" "$one"'
check "no personal path in it" '! grep -rIq -e "$HOME" -e "$work" "$one"'

find "$one" -exec touch -d "1 hour ago" {} +
show "$one"
new_client fresh
check "apt accepts the repository with this one file" 'as_client apt-get update'
check "without a warning" '! grep -qE "^(W|E|N):" "$client/log"'
check "apt fetches the index by its hash" 'grep -q "GET /apt/dists/stable/main/binary-amd64/by-hash/SHA256/" "$work/server.log"'
check "apt offers version 1.0" '[[ $(candidate) == 1.0 ]]'
check "apt would install it" 'as_client apt-get --simulate install pacha && grep -q "^Inst pacha (1.0 Pacha:stable" "$client/log"'
check "apt downloads it, unchanged" 'as_client apt-get download pacha && cmp -s "$first" "$client/pacha_1.0_amd64.deb"'

installed="Package: pacha
Status: install ok installed
Version: 1.0
Architecture: amd64
Maintainer: pacha <pacha@localhost>
Description: test of the repository

"
new_client updated "$installed"
as_client apt-get update
publish "$second" owner owner "$two"
show "$two"
check "a new version reaches those who have the old one" \
    'as_client apt-get update && as_client apt-get --simulate upgrade && grep -q "^Inst pacha \[1.0\] (2.0 Pacha:stable" "$client/log"'

forged() {
    rm -rf "$work/forged"
    cp -r "$one" "$work/forged"
    show "$work/forged"
}
forged
sed -i 's/^Version: 1.0$/Version: 9.0/' "$work/forged/apt/dists/stable/main/binary-amd64/Packages"
gzip -9nkf "$work/forged/apt/dists/stable/main/binary-amd64/Packages"
for index in "$work"/forged/apt/dists/stable/main/binary-amd64/by-hash/SHA256/*; do
    cp "$work/forged/apt/dists/stable/main/binary-amd64/Packages" "$index"
done
new_client index
check "a changed index is refused" '! as_client apt-get update && grep -qE "Hash Sum mismatch|unexpected size" "$client/log" && [[ $(candidate) != 9.0 ]]'

forged
sed -i 's/^Label: Pacha$/Label: Other/' "$work/forged/apt/dists/stable/InRelease"
new_client release
check "a changed signed file is refused" '! as_client apt-get update && grep -q "InRelease. is not signed" "$client/log"'

forged
new_client package
as_client apt-get update
cp "$second" "$work/forged/apt/pool/main/p/pacha/pacha_1.0_amd64.deb"
check "a changed package is refused" '! as_client apt-get download pacha && grep -qE "Hash Sum mismatch|unexpected size" "$client/log" && [[ ! -e $client/pacha_1.0_amd64.deb ]]'

publish "$second" stranger stranger "$work/strange"
forged
new_client stranger
rm -r "$work/forged/apt"
cp -r "$work/strange/apt" "$work/forged/apt"
check "a repository signed by someone else is refused" '! as_client apt-get update && grep -q "InRelease. is not signed" "$client/log"'

publish "$first" stranger owner "$work/mismatch"
code=$?
check "a secret key that is not the published one stops everything" \
    '[[ $code -ne 0 && ! -e $work/mismatch ]] && grep -q "is not the secret half" "$work/publish.log"'
publish "$first" nobody owner "$work/keyless"
code=$?
check "so does a missing key" '[[ $code -ne 0 && ! -e $work/keyless ]] && grep -q PACHA_APT_KEY "$work/publish.log"'
publish "$work/other_1.0_amd64.deb" owner owner "$work/stray"
code=$?
check "so does another package than pacha" '[[ $code -ne 0 && ! -e $work/stray ]] && grep -q "not pacha" "$work/publish.log"'
(cd "$work" && PACHA_APT_KEY=$(cat owner.key) PACHA_APT_PUBLIC=owner.asc "$root/tools/apt-repository.sh" pacha_1.0_amd64.deb here/site > publish.log 2>&1)
code=$?
check "paths are read from the current folder" '[[ $code -eq 0 && -s $work/here/site/apt/dists/stable/InRelease ]]'
check "the address is the one of GitHub Pages" \
    'grep -qx "URIs: https://jonasjallet.github.io/pacha/apt" "$work/here/site/pacha.sources"'
check "the README gives this address" \
    'grep -q "^sudo wget -O /etc/apt/sources.list.d/pacha.sources https://jonasjallet.github.io/pacha/pacha.sources$" "$root/README.md"'
published=$(GNUPGHOME="$work/owner" gpg --batch --show-keys --with-colons "$root/data/apt/pacha.asc" 2> /dev/null)
check "the published key only signs, and carries no address" \
    '[[ $(grep -c "^pub:" <<< "$published") -eq 1 && $(cut -d: -f1,12 <<< "$published" | grep "^pub:") == pub:scSC && $published == *"Pacha apt repository"* && $published != *@* ]]'
check "its secret half is not in this repository" '! git -C "$root" grep -q -e "BEGIN PGP PRIVATE" -- ":!tests/apt/test.sh"'
publish "$second" owner owner "$one"
code=$?
check "an existing folder is left alone" \
    '[[ $code -ne 0 && -e $one/apt/pool/main/p/pacha/pacha_1.0_amd64.deb && ! -e $one/apt/pool/main/p/pacha/pacha_2.0_amd64.deb ]]'

echo "$((total - failed))/$total checks passed"
(( failed == 0 ))
