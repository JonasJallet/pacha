#!/bin/bash
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
output=$(PACHA_TEST_TIMEOUT="${PACHA_TEST_TIMEOUT:-150}" PACHA_TEST_KEEP=1 \
    "$here/run.sh" "$here/native-carry.js" --x11=pacha --screens=1280x720,1024x768 2>&1)
status=$?
work=$(sed -n 's/^Work folder: //p' <<< "$output")
grep -E '"summary"|"ok": false' -A2 <<< "$output"
if [[ -z $work || ! -f $work/out/films.json ]]; then
    echo "No film: the scenario did not finish (code $status)."
    exit 1
fi
python3 -I "$root/tools/duplicates.py" "$work/out"
films=$?
if (( status == 0 && films == 0 )); then
    rm -rf "$work"
    exit 0
fi
echo "Frames kept in $work/out"
exit 1
