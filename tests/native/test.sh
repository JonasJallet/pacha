#!/bin/bash
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
built="${PACHA_BINARY:-$root/target/debug/pacha}"
[[ -x $built ]] || { echo "Program missing: $built (build it first)." >&2; exit 2; }

work=$(mktemp -d "${TMPDIR:-/tmp}/pacha-native.XXXXXX")
trap 'rm -rf "$work"' EXIT
export HOME="$work/home" XDG_RUNTIME_DIR="$work/run" XDG_CONFIG_HOME="$work/config"
export XDG_STATE_HOME="$work/state" XDG_DATA_HOME="$work/data"
export XDG_CONFIG_DIRS="$work/xdg-system"
unset DISPLAY WAYLAND_DISPLAY CLAUDE_CONFIG_DIR
mkdir -p "$HOME/.claude" "$XDG_RUNTIME_DIR" "$work/bin"
cp "$built" "$work/bin/pacha"
cat="$work/bin/pacha"
installed="$XDG_DATA_HOME/pacha/pacha"
settings="$HOME/.claude/settings.json"
events="$XDG_RUNTIME_DIR/pacha/events"
status="$XDG_RUNTIME_DIR/pacha/status"

total=0
failed=0
check() {
    total=$((total + 1))
    if ! eval "$2"; then
        failed=$((failed + 1))
        echo "FAILED  $1"
    fi
}
count() { find "$1" -maxdepth 1 -name '*.json' 2>/dev/null | wc -l; }
json() { python3 -I -c "import json,sys; d=json.load(open(sys.argv[1])); print(eval(sys.argv[2]))" "$settings" "$1"; }

SID='aaaaaaaa-0000-4000-8000-000000000001'
payload="{\"session_id\":\"$SID\",\"cwd\":\"/tmp/x\",\"hook_event_name\":\"Stop\",\"last_assistant_message\":\"Done, “quoted” ✓.\"}"

out=$("$cat" --version); check "the version is shown" '[[ $out == "pacha "[0-9]* ]]'
out=$("$cat" --help); check "the help lists the commands" '[[ $out == *install* && $out == *status* && $out == *quiet* && $out == *play* && $out == *yarn* && $out == *home* ]]'
out=$("$cat" dance 2>&1); code=$?
check "an unknown command is refused with the help" '[[ $code -eq 2 && $out == *"Unknown command"* ]]'

out=$(printf '%s' "$payload" | "$cat" hook 2>&1); code=$?
check "without the cat folder, the event script does nothing and succeeds" \
    '[[ $code -eq 0 && -z $out && ! -e $XDG_RUNTIME_DIR/pacha ]]'

mkdir -p "$events" "$status"
out=$(printf '%s' "$payload" | "$cat" hook 2>&1); code=$?
files=("$events"/*.json)
check "the event is dropped as is, with no output" \
    '[[ $code -eq 0 && -z $out && $(count "$events") -eq 1 && $(<"${files[0]}") == "$payload" ]]'
check "no temporary file is left" '[[ $(ls -A "$events" | wc -l) -eq 1 ]]'
rm -f "$events"/*.json

for _ in 1 2 3 4 5; do printf '%s' "$payload" | "$cat" hook; done
check "five events in a row give five files" '[[ $(count "$events") -eq 5 ]]'
rm -f "$events"/*.json

out=$("$cat" hook < /dev/null 2>&1); code=$?
check "an empty input drops nothing" '[[ $code -eq 0 && $(count "$events") -eq 0 ]]'

head -c 600000 /dev/zero | tr '\0' 'x' | "$cat" hook
files=("$events"/*.json)
check "an oversized event is cut at 250,000 characters" '[[ $(wc -c < "${files[0]}") -eq 250000 ]]'
rm -f "$events"/*.json

for index in $(seq 1 300); do : > "$events/full-$index.json"; done
printf '%s' "$payload" | "$cat" hook
check "beyond 300 pending events, stacking stops and it is noted" \
    '[[ $(count "$events") -eq 300 && -e $XDG_RUNTIME_DIR/pacha/overflow ]]'
rm -f "$events"/*.json "$XDG_RUNTIME_DIR/pacha/overflow"

bar="{\"session_id\":\"$SID\",\"context_window\":{\"used_percentage\":42}}"
out=$(printf '%s' "$bar" | "$cat" statusline 2>&1); code=$?
check "without an original command, the bar is empty but the state is kept" \
    '[[ $code -eq 0 && -z $out && $(<"$status/$SID.json") == "$bar" ]]'

mkdir -p "$XDG_CONFIG_HOME/pacha"
printf '%s' "read -r line; printf 'bar:%s' \"\${#line}\"" > "$XDG_CONFIG_HOME/pacha/statusline-original"
out=$(printf '%s' "$bar" | "$cat" statusline 2>&1); code=$?
check "the original command gets the state and its output becomes the bar" '[[ $code -eq 0 && $out == "bar:${#bar}" ]]'

printf '%s' 'exit 7' > "$XDG_CONFIG_HOME/pacha/statusline-original"
printf '%s' "$bar" | "$cat" statusline; code=$?
check "the exit code of the original command is returned" '[[ $code -eq 7 ]]'

rm -f "$status"/*.json
printf '%s' '{"session_id":"../../escape"}' | "$cat" statusline
check "a dubious session id writes nothing" '[[ $(count "$status") -eq 0 && ! -e $XDG_RUNTIME_DIR/escape.json ]]'
rm -f "$XDG_CONFIG_HOME/pacha/statusline-original"

cat > "$settings" <<'JSON'
{
  "model": "opus",
  "statusLine": {"type": "command", "command": "echo my-bar", "refreshInterval": 30},
  "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "echo other"}]}]}
}
JSON
before=$(<"$settings")

out=$("$cat" install --dry-run 2>&1); code=$?
check "a dry run changes nothing" '[[ $code -eq 0 && $(<"$settings") == "$before" && ! -e $installed ]]'

out=$("$cat" install --autostart 2>&1); code=$?
check "the installation succeeds and says so" '[[ $code -eq 0 && $out == *"Installation complete"* ]]'
check "the program is copied to its place" '[[ -x $installed ]] && cmp -s "$cat" "$installed"'
check "the seven events call the installed program" \
    '[[ $(json "sum(1 for e in d[\"hooks\"].values() for g in e for h in g[\"hooks\"] if h[\"command\"].endswith(\"pacha'"'"' hook\") or h[\"command\"].endswith(\"pacha'"'"' hook --wait\"))") -eq 7 ]]'
check "the permission event waits for the answer from the bubble" \
    '[[ $(json "[h for g in d[\"hooks\"][\"PermissionRequest\"] for h in g[\"hooks\"]][0].get(\"timeout\")") == 600 && $(json "[h for g in d[\"hooks\"][\"PermissionRequest\"] for h in g[\"hooks\"]][0].get(\"async\")") == None && $(json "[h for g in d[\"hooks\"][\"PermissionRequest\"] for h in g[\"hooks\"]][0][\"command\"].endswith(\"hook --wait\")") == True ]]'
check "the script already there is kept" '[[ $(json "d[\"hooks\"][\"Stop\"][0][\"hooks\"][0][\"command\"]") == "echo other" ]]'
check "the status line goes through the installed program" \
    '[[ $(json "d[\"statusLine\"][\"command\"]") == "'"'"'$installed'"'"' statusline" ]]'
check "the original status line command is kept" '[[ $(<"$XDG_CONFIG_HOME/pacha/statusline-original") == "echo my-bar" ]]'
check "a backup of the previous settings exists" '[[ $(cat "$settings".before-pacha-*) == "$before" ]]'
check "the launch at login is set" 'grep -q "Exec=\"$installed\"" "$XDG_CONFIG_HOME/autostart/pacha.desktop"'

command=$(json 'd["hooks"]["Stop"][1]["hooks"][0]["command"]')
printf '%s' "$payload" | sh -c "$command"
check "the command written in the settings does drop the event" '[[ $(count "$events") -eq 1 ]]'
rm -f "$events"/*.json
command=$(json 'd["statusLine"]["command"]')
out=$(printf '%s' "$bar" | sh -c "$command")
check "the wrapped status line returns the original one" '[[ $out == "my-bar" && -s $status/$SID.json ]]'

out=$("$installed" status 2>&1)
check "\"status\" says the cat is not running and Claude Code is hooked up" \
    '[[ $out == *"running:              no"* && $out == *"7 of 7"* && $out == *"wrapped (quotas"* ]]'

out=$("$installed" install 2>&1)
check "installing again doubles nothing" '[[ $(json "len(d[\"hooks\"][\"Stop\"])") -eq 2 && $out == *"already wrapped"* ]]'

out=$("$installed" uninstall 2>&1); code=$?
check "the uninstallation succeeds" '[[ $code -eq 0 && $out == *"Uninstallation complete"* ]]'
check "the settings are the previous ones" \
    '[[ $(python3 -I -c "import json,sys; print(json.load(open(sys.argv[1])) == json.loads(sys.argv[2]))" "$settings" "$before") == True ]]'
check "the autostart is removed" '[[ ! -e $XDG_CONFIG_HOME/autostart/pacha.desktop ]]'
check "the installed program that was just used stays in place" '[[ -x $installed ]]'
out=$("$cat" uninstall 2>&1)
check "run from elsewhere, the uninstallation also removes the program" '[[ ! -e $installed && $out == *"nothing to remove"* ]]'

rm -f "$settings".before-* "$XDG_CONFIG_HOME/pacha/statusline-original"
printf '%s' "$before" > "$settings"
"$cat" install > /dev/null 2>&1
rm -f "$settings".before-* "$XDG_CONFIG_HOME/pacha/statusline-original"
out=$("$cat" uninstall 2>&1)
check "a status line that stays wrapped keeps the program it calls" \
    '[[ -x $installed && $out == *"Program kept"* && $(json "d[\"statusLine\"][\"command\"]") == *"statusline" ]]'
printf '%s' 'echo my-bar' > "$XDG_CONFIG_HOME/pacha/statusline-original"
out=$("$cat" uninstall 2>&1)
check "once the original command is found again, the uninstallation finishes" \
    '[[ ! -e $installed && $(json "d[\"statusLine\"][\"command\"]") == "echo my-bar" ]]'
rm -f "$settings".before-*

printf '%s' '[1, 2]' > "$settings"
out=$("$cat" install 2>&1); code=$?
check "unexpected settings are not touched, and it is said" \
    '[[ $code -eq 1 && $(<"$settings") == "[1, 2]" && $out == *"not a JSON object"* ]]'

moved="$work/claude-pro"
mkdir -p "$moved"
printf '%s' '{"model": "opus"}' > "$moved/settings.json"
memo="$XDG_CONFIG_HOME/pacha/claude-dir"
out=$(CLAUDE_CONFIG_DIR="$moved" "$cat" install 2>&1); code=$?
check "the installation follows the Claude Code folder given by the environment" \
    '[[ $code -eq 0 && $(<"$moved/settings.json") == *"pacha"*hook* && $(<"$settings") == "[1, 2]" ]]'
check "this folder is remembered, and it is said" '[[ $(<"$memo") == "$moved" && $out == *"remembered: $moved"* ]]'
out=$("$installed" status 2>&1)
check "without the variable, \"status\" still looks in the right place" '[[ $out == *"7 of 7"* ]]'
out=$("$cat" uninstall 2>&1); code=$?
check "without the variable, the uninstallation still undoes the right settings" \
    '[[ $code -eq 0 && $(<"$moved/settings.json") != *"pacha"* && ! -e $installed ]]'
printf '%s' '{"model": "opus"}' > "$settings"
out=$("$cat" install 2>&1); code=$?
check "an installation without the variable goes back to the usual folder and forgets it" \
    '[[ $code -eq 0 && ! -e $memo && $(<"$settings") == *"pacha"*hook* && $(<"$moved/settings.json") != *"pacha"* ]]'
"$cat" uninstall > /dev/null 2>&1
rm -f "$settings".before-* "$settings".before-removal-* "$moved"/settings.json.before-*

package="$XDG_CONFIG_DIRS/autostart/pacha.desktop"
mkdir -p "${package%/*}"
printf '%s\n' '[Desktop Entry]' 'Type=Application' 'Name=Pacha' 'Exec=/usr/bin/pacha' > "$package"
out=$("$cat" uninstall 2>&1); code=$?
check "with the package, the uninstallation leaves the start at login alone, and says so" \
    '[[ $code -eq 0 && -e $package && ! -e $XDG_CONFIG_HOME/autostart/pacha.desktop && $out == *"goes away with the package"* ]]'
rm -rf "$XDG_CONFIG_DIRS"

lasting="$HOME/.cache/pacha"
mkdir -p "$lasting/events" "$lasting/status" "$XDG_STATE_HOME/pacha"
printf '%s' "$payload" | env -u XDG_RUNTIME_DIR "$cat" hook
printf '%s' "$bar" | env -u XDG_RUNTIME_DIR "$cat" statusline
check "with no cat running, nothing is dropped in a folder that outlives the session" \
    '[[ $(count "$lasting/events") -eq 0 && $(count "$lasting/status") -eq 0 ]]'
: > "$XDG_STATE_HOME/pacha/pacha.lock"
exec 8< "$XDG_STATE_HOME/pacha/pacha.lock"
flock -x 8
printf '%s' "$payload" | env -u XDG_RUNTIME_DIR "$cat" hook
printf '%s' "$bar" | env -u XDG_RUNTIME_DIR "$cat" statusline
check "with a cat running, the event and the status line state are dropped there" \
    '[[ $(count "$lasting/events") -eq 1 && $(count "$lasting/status") -eq 1 ]]'
out=$(env -u XDG_RUNTIME_DIR "$cat" 2>&1); code=$?
check "a second cat refuses to start while the first one holds the lock" '[[ $code -eq 1 && $out == *"already running"* ]]'
exec 8<&-
rm -rf "$lasting"

out=$("$cat" test 2>&1); code=$?
check "with no cat running, \"test\" fails and says so" '[[ $code -eq 1 && $out == *"not running"* ]]'
check "a refused command leaves no file" '[[ $(count "$events") -eq 0 ]]'

out=$("$cat" play 2>&1); code=$?
check "with no cat running, \"play\" fails and says so" '[[ $code -eq 1 && $out == *"not running"* ]]'

out=$("$cat" yarn 2>&1); code=$?
check "with no cat running, \"yarn\" fails and says so" '[[ $code -eq 1 && $out == *"not running"* ]]'

out=$("$cat" quiet on 2>&1); code=$?
check "\"quiet on\" with no cat is saved for its next start" \
    '[[ $code -eq 0 && $(<"$XDG_CONFIG_HOME/pacha/prefs.json") == *"\"quiet\":true"* ]]'
"$cat" discreet on > /dev/null 2>&1
check "a second setting keeps the first one" \
    '[[ $(<"$XDG_CONFIG_HOME/pacha/prefs.json") == *"\"quiet\":true"* && $(<"$XDG_CONFIG_HOME/pacha/prefs.json") == *"\"discreet\":true"* ]]'
out=$("$cat" quiet maybe 2>&1); code=$?
check "\"quiet\" asks for on or off" '[[ $code -eq 2 ]]'

rm -rf "$XDG_STATE_HOME/pacha"
start=$(date +%s%N)
out=$(script -qec "$cat" /dev/null < /dev/null 2>&1); code=$?
elapsed=$(( ($(date +%s%N) - start) / 1000000 ))
check "started from a terminal, it gives the prompt back at once, saying nothing ($elapsed ms)" \
    '[[ $code -eq 0 && -z ${out//[$'"'"'\r\n'"'"']/} && $elapsed -lt 1000 ]]'
for _ in $(seq 20); do [[ -e $XDG_STATE_HOME/pacha/pacha.lock ]] && break; sleep 0.1; done
check "the detached cat did start" '[[ -e $XDG_STATE_HOME/pacha/pacha.lock ]]'
out=$("$cat" < /dev/null 2>&1); code=$?
check "with redirected outputs, it stays in the foreground" '[[ $code -ne 0 && $out == *"[pacha]"* ]]'

out=$("$cat" stop 2>&1); code=$?
check "\"stop\" writes the stop file" '[[ $code -eq 0 && -e $XDG_CONFIG_HOME/pacha/stop ]]'
out=$("$cat" test 2>&1); code=$?
check "when stopped, the gestures say so" '[[ $code -eq 1 && $out == *"is stopped"* ]]'

out=$("$cat" 2>&1); code=$?
check "when stopped, the cat does not open and says so" '[[ $code -eq 0 && $out == *"is stopped"* ]]'
out=$("$cat" start 2>&1); code=$?
check "\"start\" removes the stop file and says that a cat without a display stopped" \
    '[[ $code -eq 1 && ! -e $XDG_CONFIG_HOME/pacha/stop && $out == *"stopped as soon as it started"* ]]'

nosound="$work/no-sound"; mkdir -p "$nosound"
for tool in sh env cat; do ln -sf "$(command -v $tool)" "$nosound/$tool"; done
out=$(PATH="$nosound" "$cat" status 2>&1)
check "\"status\" says no sound player is there" '[[ $out == *"sound player:         none, the cat stays silent"* ]]'
printf '#!/bin/sh\nexit 0\n' > "$nosound/pw-play"; chmod +x "$nosound/pw-play"
out=$(PATH="$nosound" "$cat" status 2>&1)
check "\"status\" names the sound player found" '[[ $out == *"sound player:         pw-play"* ]]'

"$cat" --help >&- 2>&-; code=$?
check "a closed output does not crash the program" '[[ $code -eq 0 ]]'
"$cat" dance >&- 2>&-; code=$?
check "nor a closed error output" '[[ $code -eq 2 ]]'

echo "$((total - failed))/$total checks passed"
(( failed == 0 ))
