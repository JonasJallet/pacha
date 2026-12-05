#!/bin/bash
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
status=0
for scenario in native-carry.js native-yarn.js; do
    output=$(PACHA_TEST_TIMEOUT="${PACHA_TEST_TIMEOUT:-300}" PACHA_TEST_KEEP=1 \
        "$here/run.sh" "$here/$scenario" --x11=pacha --screens=1280x720,1024x768 2>&1)
    code=$?
    work=$(sed -n 's/^Work folder: //p' <<< "$output")
    echo "── $scenario"
    grep -E '"summary"|"ok": false' -A2 <<< "$output"
    if [[ -z $work || ! -f $work/out/films.json ]]; then
        echo "No film: the scenario did not finish (code $code)."
        status=1
        continue
    fi
    python3 -I "$root/tools/duplicates.py" "$work/out"
    films=$?
    if (( code == 0 && films == 0 )); then
        rm -rf "$work"
    else
        echo "Frames kept in $work/out"
        status=1
    fi
done
exit $status
