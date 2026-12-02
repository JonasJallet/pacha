#!/bin/bash
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
output=$(CHAT_MEME_TEST_TIMEOUT="${CHAT_MEME_TEST_TIMEOUT:-150}" CHAT_MEME_TEST_KEEP=1 \
    "$here/run.sh" "$here/natif-prise.js" --no-extension --x11=pacha --screens=1280x720,1024x768 2>&1)
status=$?
work=$(sed -n 's/^Dossier de travail : //p' <<< "$output")
grep -E '"summary"|"ok": false' -A2 <<< "$output"
if [[ -z $work || ! -f $work/out/films.json ]]; then
    echo "Pas de film : le scénario n'est pas allé au bout (code $status)."
    exit 1
fi
python3 -I "$root/tools/doublon.py" "$work/out"
films=$?
if (( status == 0 && films == 0 )); then
    rm -rf "$work"
    exit 0
fi
echo "Images gardées dans $work/out"
exit 1
