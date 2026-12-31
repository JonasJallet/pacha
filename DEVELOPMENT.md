# Pacha: development

What the [README](README.md) and the [user guide](GUIDE.md) do not say: building, how it is made, the sounds, what the cat costs, its limits, its tests and its checks.

## Building it yourself

You need Rust (`rustup`). The scripts look for `cargo` in `~/.cargo/bin` (`CARGO` names another one), and `tools/check-targets.sh` looks for `rustup` there too (`RUSTUP`). You also need a C linker: `sudo apt install build-essential`. `tools/package-deb.sh` names what is missing before it builds.

```bash
tools/cargo-capped.sh build --release -p pacha    # cargo under a memory cap (3 GiB), one build at a time
target/release/pacha                              # started from a terminal, it says which folder or file stops it, or detaches and gives the prompt back
target/release/pacha run                          # or in the foreground, to see its messages (PACHA_TRACE=1: its trace)
tools/package-deb.sh                              # the package: dist/pacha_<version>_amd64.deb
```

`PACHA_MEMORY` (3G by default) and `PACHA_JOBS` (4) change the cap and the number of parallel jobs. The package's build is compiled separately (`target/package`), with the paths of your home folder removed from the program. `PACHA_BINARY` packages an already built program instead, `PACHA_PACKAGE_OUT` changes the output folder. A program needs a glibc at least as recent as the functions it was linked with: the package reads that version from the program and asks for it (`libc6 (>= …)`), so that `apt` refuses it on an older system instead of installing a cat that cannot start. The package's `copyright` file gives Pacha's own licence ([LICENSE](LICENSE)), then the sound sources, then the licence of every crate compiled into the program, the fonts egui draws with included: `tools/notices.py` finds them with `cargo tree` and takes the texts each crate ships; a font whose crate leaves out its licence finds it in `data/licenses/`.

Without the package, `pacha install` does the hookup by hand: it copies the program to `~/.local/share/pacha/` and adds it to Claude Code's settings (`--dry-run` shows what would be done, `--autostart` starts it with the session). `pacha uninstall` undoes everything. If your Claude Code settings live elsewhere (`CLAUDE_CONFIG_DIR`), run `install` from a terminal that knows this variable: the folder is remembered for the cat started with the session.

<details>
<summary><b>On Windows and macOS</b></summary>

<br>

The code is written for all three systems. Outside Linux, **it has never been run**. `tools/check-targets.sh` puts it through the compiler's type check for Windows and for macOS, and through the lints with `PACHA_CHECK=clippy`: this proves that each system's own code is well written, not that it behaves well. It needs both targets once, `rustup target add x86_64-pc-windows-gnu aarch64-apple-darwin` run in the repository, and fails when one is missing.

- The window: transparent, borderless, above the others, out of the taskbar, against the taskbar (Windows) or the Dock (macOS). On macOS, no Dock icon, no menu bar, on every desktop. A fullscreen window should not hide it: it is topmost on Windows, and it asks to join the fullscreen spaces on macOS.
- A single screen, the main one: carrying happens there, and the laser too.
- `install`: on Windows, the event script is written without a shell, and the status line is not wrapped (no quota, no context).
- Autostart: the registry "Run" key (Windows), `~/Library/LaunchAgents` (macOS).
- Sounds: `PlaySound` from memory on Windows, `afplay -v` on macOS.
- The terminal on Windows: the release build has no console of its own. `pacha start`, `pacha status` and the other commands attach to the terminal's to answer, `pacha` alone and `pacha run` do not: what they say is lost.

Expected limits: the cat's whole window receives the mouse, clicking it can give it the keyboard, an unsigned executable triggers a warning (SmartScreen, Gatekeeper). On GitHub, `.github/workflows/check.yml` lints and tests the program on all three systems, and `build.yml` checks the dependencies, then builds it for each release, with a `copyright` file beside each program. It also builds the `.deb` package of the release, on Ubuntu 22.04 so that it needs no more than glibc 2.35, then installs it and runs `pacha --version` on Ubuntu 22.04, 24.04 and 26.04 and on Debian 12 and 13: the window is not opened there.

</details>

### The apt repository

`https://jonasjallet.github.io/pacha` holds the package of the latest release and what `apt` needs to find it. `.github/workflows/apt.yml` makes it again at each release, or by hand (`gh workflow run apt.yml`): `tools/apt-repository.sh` writes and signs it, the cat is installed from it on Ubuntu 22.04, 24.04 and 26.04 and on Debian 12 and 13, then it goes online, and the cat is installed once more from its address, with the commands of the README. If one system refuses it, the old one stays online.

`pacha.sources` names the address and carries the public key: it is the only file a user adds, and `apt` trusts that key for this repository only. The key is used for nothing else, and never expires. Its public half is `data/apt/pacha.asc`. Its secret half is the secret `APT_SIGNING_KEY` of the `github-pages` environment, which only `main` and the `v*` tags can read, with a copy off GitHub, which never shows a secret again. To make a key, from this repository:

```bash
export GNUPGHOME=$(mktemp -d)
gpg --batch --passphrase '' --quick-generate-key "Pacha apt repository" ed25519 sign never
gpg --armor --export > data/apt/pacha.asc
(umask 077 && gpg --armor --export-secret-keys > ~/pacha-apt-secret-key.asc)    # the copy to keep
gh secret set APT_SIGNING_KEY --env github-pages < ~/pacha-apt-secret-key.asc
```

A lost or stolen key is replaced the same way. Everyone who added the repository must then fetch `pacha.sources` again: until they do, `apt` refuses the updates.

## How it is made

[ARCHITECTURE.md](ARCHITECTURE.md) gives the four crates, the way an event takes, the frame of the window and its modules, and where an error becomes a message. This section adds the rules that the code follows.

- **The yarn game's windows** (`crates/pacha/src/yarn.rs`): the cat's own window follows it without ever changing size. The ball has a small window that lets clicks through. That window follows the ball when it rolls and stays still while the cat plays with it on the spot: it never moves while the ball changes place inside it, since the compositor may show a new image before the move. The points where the paws and the mouth meet the ball are constants of that file (`NEAR`, `FAR`, `CHEWED`), taken from the drawing.
- **In front of everything**, on Linux: a dock steps back behind a fullscreen window, so the desktop does not manage the cat's window nor the ball's (`override_redirect`). They go past the edges freely and never take the keyboard. The panel stays managed, as a notification, because a nickname is typed in it: it refuses the keyboard except while a session is renamed (`platform/x11/panel.rs`).
- **What the desktop no longer does for them**: when a screen goes away, the thread that watches the screens brings the window back at once (`platform/x11/stray.rs`), since the drawing loop is held up. During a laser game or while carried, the window goes one row past the bottom of the screens: at their exact size, GNOME takes it for a fullscreen window and hides its bar.
- **The clicks**: on X11, the window gives the server the cat's outline, and only the outline takes clicks. `PACHA_SHAPE=off` disables it.
- **A game started while the cat lands** (the 250 ms after it is put down) is accepted at once and begins when the landing ends: until then no ball is thrown or drawn, and the cat does not run after the laser. Stopped before that, it leaves nothing pending.
- **A window must never be entirely off the screens**: Xwayland then gives it one frame a second, and since the ball is drawn in the same loop as the cat, the whole program would freeze for about a second (seen past an outer edge and in the gap under a smaller screen). The ball never leaves the screens and rolls on the floor under it, and the program brings back any window whose center would be off every screen.
- **The screens**, on Linux, are read from X itself (RandR): winit's list could keep a disabled screen, and the cat stayed on it, invisible.
- **The truth is on disk**: the state is rebuilt at each start, what happened during an absence is not retold, only the sessions still waiting get their bubble.
- **Claude Code's settings** (`crates/pacha-desk/src/setup/install.rs`): the new text is written beside the file, as `settings.json.<pid>.pacha-tmp`, then takes its name. What a killed program left there is removed the next time the file is rewritten, once no process has its number. If the file changed since it was read, or appeared where there was none, it is left as it is and the attempt stops there. A file that did not exist is created in place, and removed if it cannot be written whole. There is no lock with Claude Code: what it writes between that check and the renaming is lost.

### Answering from the bubble

Claude Code's `PermissionRequest` hook is the only synchronous one (`pacha hook --wait`, no `async`, `timeout` 600 s). A connection made before 0.7.0 calls plain `pacha hook`, which never waits, and the bubble keeps only “Seen”.

1. `pacha hook --wait` tags the event with a request id (`pacha_request`), drops it in `events/` as usual, then waits up to 590 s for `requests/<id>.json` in the runtime folder. `PACHA_REQUEST_WAIT_MS` shortens the wait for the tests.
2. The brain looks up the hook's process, whose number is in the request id. If it is there, the brain keeps the request with its session and shows a decision bubble. If it is gone, the bubble has no card.
3. After a click, the brain looks again, then writes the answer, and `pacha hook` prints Claude Code's decision (`allow`, `deny` with `interrupt`, or the menu's `answers`). If the hook is gone, or if the answer cannot be written, the bubble says for 10 s that the answer did not reach Claude, and the session counts in the badge again.

`tag_payload` cuts each text of `tool_input` at 12,000 characters. When the whole is still over 250,000, it drops the permission suggestions, then shortens by steps, down to 500 characters a text and 100 items a list. The command, the paths, the URL and every request to leave the sandbox always stay, cut if they must be. A text or a list that was cut ends with “…”, and the card says that the request is cut. When no step is enough, those fields and the first twenty stay.

At each start, the brain removes what an interrupted exchange left: in `requests/`, the answers that no hook took (`r<number>-<hexadecimal>.json`) and their temporary files, in the runtime folder, `events/` and `status/`, the temporary files at least 10 s old. In `requests/`, a file of another name stays. `health.json` and `overflow` are removed too.

When the hook does not wait, or stops waiting:

- It waits only for the cat that was running when the request came: if that cat stops, or another one takes its place, it gives up. It also gives up when nobody has read the request after 10 s.
- With no cat running, it leaves the event only in a folder that the system clears at logout (`XDG_RUNTIME_DIR`), and a permission request then loses its details.
- It reads at most 1,000,000 bytes. A longer request cannot be understood: it gets no id, so the bubble has no card.
- When 300 events are waiting to be read, it leaves none, only the file `overflow`.
- It writes nothing when the exchange folder is refused (see [below](#what-the-cat-does-not-protect-from)).

The brain never keeps a request whose bubble is neither shown nor queued: it writes `gone`. For a request of the session itself, that happens when the session moves on (answer given where it runs) or ends, when it asks again, when the card is marked seen, when a permission bubble without a card closes, in quiet mode, when the request arrives just after its session ended, when it expires (`requestWaitMs`) and when the cat stops. On `gone`, or with no answer in time, the hook prints no decision, removes its event if nobody read it and, if a cat runs, drops a `RequestEnd` event, which removes a bubble still waiting for that request.

A request of an agent (its event has an `agent_id`) is held apart (`of_agents`, `crates/pacha-core/src/engine/agents.rs`), because several can come at once and nothing is asked in the terminal while their hooks wait. Each has its card, one at a time, in the order they came. Its questions and its plans are not: they follow the rules of the session. Neither the end of the turn, nor a new message, nor what Claude Code writes of the session gives it back: only its own end does, the end of the session, quiet mode, `requestWaitMs`, the stop of the cat, or “Seen”, which gives back all those of the session. While a bubble without a card of the session is on screen, “Seen” is for that bubble only, on the board too. When its hook is gone, because the agent was stopped, its card leaves as soon as an event comes, the registry changes or the engine's timer rings. An answer that could not be written brings its card back after the bubble that says so. While one waits, the board and the badge show the session as waiting, since the first one, unless the session waits itself.

Of two requests of the session itself, which only come when a hook outlives its question, only the last one has a card: the other one is asked in the terminal. Its session stays unseen once the card is answered (`another_waits`), so the badge still counts it, until the session changes state or is marked seen. The other one does not count when its hook has already left: it is taken as answered in the terminal. This is not saved in `state.json`.

The exception is a request whose hook looks gone when the cat reads it: it gets neither a card nor `gone`. If that hook is alive all the same, for example in a container that shares the folder, nobody tells it, and it can wait up to 590 s. An answer to the session itself that could not be written leaves its hook waiting in the same way.

What the card says is decided in `crates/pacha-core/src/card/`, in this order:

- **What leaves the sandbox**, in red, for any value but `false`: `dangerouslyDisableSandbox`, and for Bash `wantsUnfiltered`, `wantsLocalPorts` and `allowed_domains`.
- **A command**: the command, then the other fields, the short ones first (one line, 240 units at most).
- **An edit, a written file**: the file, then the old text after `- ` and the new one after `+ `, or the content, then the other fields. An empty text and `replace_all` come before the change.
- **Another tool**: its main fields (`known_fields`, then `FIELDS_ALWAYS_KEPT`), then the short ones, then the long ones.
- **A question**: its text when the bubble cannot hold it whole, then each answer with what it means, in the order of the buttons, then the rest.

A field is written `name: value`, even when it is empty or `null`. Only these are left out, when they are `false`: the four sandbox fields and `run_in_background` of a command, `replace_all` of an edit, `multiSelect` of a question. A card holds 2,000 lines of 12,000 units and 1,000 fields, a line is reserved for each field, and the card says when something is cut. `ExitPlanMode` never has a card.

The folder of the request, never the session's, stands above the card of a command, of another tool, and of a file whose path is relative: whole up to 96 units, else its first 48, “…”, and its last 47.

A question has a card when it is alone, takes one answer and offers two or three, outside discreet mode. The button shows a cleaned label and sends the exact one, and the hook refuses an answer that was not offered. When a label is wider than 32 columns, the card has no answer button: the answers are read on it and given where the session runs.

The window (`crates/pacha/src/stage/card.rs`) lays the card out:

- A command, the content of a file, the texts of an edit, the source of a cell and a question written whole stand on a tinted ground (`field` in `theme.rs`, light or dark). The core says which lines they are (`text_at`). A text can draw a line, it cannot change its ground, so a line of a command that reads as a field does not pass for one. Nothing else on a card has this ground, not even the `command` of an MCP tool.
- 3 rows, 8 once opened. Red rows make the card of a command or of another tool taller, so that 2 rows stay under them, 8 once opened, 16 in all at most: the command is seen under them.
- It scrolls row by row, and fades above a grey chevron when it goes on.
- The rest of a line too long for the card is set in (`STEP_IN`), with a line in the margin.
- A request that could not be read has no text, and the bubble says so.

A character that could mislead is written as its code (`‹U+001B›`) or between marks (`‹–›`). The rules are in `crates/pacha-core/src/`: `text.rs` (what cannot be seen) and `text/`.

- **In every text**, what cannot be seen is a code: controls, direction marks, characters without width, skin tones, and Hebrew and Arabic letters, which turn the reading order around. Only a mark in its place stays: U+FE0F right after a symbol, a Japanese voicing mark right after a kana.
- **What is run or opened** (`exact`, `exact_name`): outside ASCII, only the letters that `letters.rs` knows, with their accents, and a short list of signs that cannot be mistaken (`is_common` in `signs.rs`: `€`, `✓`, most emoji) stay bare. A kana or a kanji that reads as an ASCII sign, such as `ノ` or `二`, stays only beside another Japanese letter, and never when it is doubled (`刂` and `巜` never do), and `、` or `。` only beside Japanese. The signs of ordinary texts that can pass for ASCII, such as dashes, curved quotes, `«`, `»` and arrows, stand between marks. The rest is a code: a letter that passes for a Latin one beside Latin letters, every blank outside ASCII, and `‹` itself, so that a typed mark does not pass for one of ours.
- **What is read** (`visible`): only these are a code too: what is drawn like an ASCII sign, a letter drawn the same as a Latin one in a word that has Latin letters, or that a sign such as `.`, `/` or `-` ties to one that has, a private use character, the `‹` of a typed code, and U+00A0, U+202F or U+3000, except in their usual place (before `:`, among Japanese letters). In a mixed word, a letter that is only close to a Latin one (`ρaypal`) stays bare.
- **In the host of an address**, after `://`, everything outside ASCII is a code under both rules (`address.rs`). In what is run or opened, one slash is enough after `http:`, `https:`, `ftp:` or `ssh:`, and a letter outside ASCII that is not Japanese is also a code between the host and the next `/` or blank, when a dot stands there: the value beside an address in JSON (`"nom":"Rémi"`) stays as it is.
- **A tab** is two spaces, and a code in a name, a path, an address, or a text to run that holds `<<-`: there a tab before the last word ends the block, two spaces do not.
- **In an edit**, two lines, one of each half, that read alike show as codes the blanks, or the signs and letters outside ASCII, that tell them apart (`twins.rs`). Signs are compared by the ASCII sign that they read as, so `、` against `,` leaves the rest of a Japanese line as it is. An accent written apart from its letter (`e` and U+0301) is a code when the other half has the whole letter (`accents.rs`).

The command, the paths, what leaves the sandbox and the names of tools and fields count as run or opened. `card/run.rs` adds the fields called `command`, `args`, `keys`, `url` and the like, the scripts, known by the name where their path leads, `.` and `..` followed (`.sh`, `.ps1`, `Makefile`, a git hook), or by `#!`, the source of a cell that is not `markdown`, and what a tool unknown to the cat receives, except a text of several lines. The rest is read.

A new text goes through one of these three functions where it comes in, and only once: a second pass would write our own codes out. What is cut or put in a phrase afterwards goes through `visible_again`, which keeps them.

`crates/pacha/src/stage/tests/look_alikes.rs` measures the lists: with the fonts of the window, it draws the characters that a rule leaves bare, and fails when a sign comes too close to an ASCII one (a much wider one counts only in what is run or opened), or a letter to a Latin one. It measures Noto Sans CJK too when the machine has it, so `check.yml` installs it on Linux.

On a button, in the title or the nickname of a session and in the last sentence of Claude, what joins or tints an emoji is removed instead. On a card, the window also writes as its code a character that none of its fonts draws, or an accent that leaves no trace on its letter, then cuts again what became too long (`stage/letters.rs`).

A press on an answer or on “Seen” must begin at least 0.5 s after the card is on screen, and the delay starts again each time the card comes back (after the board, a game, carrying) or is revealed in discreet mode. “Connect”, “Update” and “Later” wait the same half second.

### What the cat does not protect from

Any program of the same account can drop events and answers in the exchange folder, and any program on the same X11 display can read the bubbles and click in them: the cat runs with your rights, and defends against neither. The package is not signed, the apt repository that serves it is.

On Linux and macOS, it keeps other accounts out: the four exchange folders (`pacha`, `events`, `requests`, `status`) are open to their owner only (0700), the files it writes there too (0600), and a folder that is a link, belongs to someone else, or sits in a folder that anyone can change (without a sticky bit) is refused. A folder of yours that was left open is closed before anything is written in it. On Windows, it only checks that they are folders.

One refused folder among the four is enough: the cat does not start, and the hook leaves, so the request is only asked where the session runs. `pacha status` names the folder at fault and says why.

The check is made when the cat starts, at each hook, status line and command sent to the cat, and before each answer (the runtime folder and `requests/`). A cat that already runs does not look again in between: until it stops, it goes on reading and writing there. So stop it first (`pacha stop`), then remove the link or close the folder that `pacha status` names, then `pacha start`.

### The cat's drawing

The cat is drawn by the program itself, in `crates/pacha-puppet/src/cat/`: no picture, no layer to assemble. At each image:

1. **What it does** (`Act`, `moves/`): each act is a function of the time that gives a `Pose`, some sixty numbers: where the hips, the chest, the head and the paws are, how far the head is turned, the ears, the lids, the mouth.
2. **From one act to the next** (`drag.rs`, `mod.rs`): two acts are never cut one after the other. Each number glides from the value and the speed it had, at its own pace: the body leads, the head follows, the ears and the tail come last. The tail is a chain that the body pulls (`chain.rs`).
3. **What never stops** (`life.rs`): breath, blinks, small looks, the twitch of an ear, the swish of the tail.
4. **The body** (`skeleton.rs`, `skull.rs`): the legs are bent from the paw up, so that a paw on the ground does not slide. The near paws are always those on our side: when the cat faces right, its pose is mirrored, so that every act looks the same both ways. The head is a solid turned in space: when it turns, the far ear goes behind it by itself.
5. **The drawing** (`paint.rs`, `face.rs`, `outfit.rs`): curves and fills, on a canvas (`raster.rs`) that only paints what the cat covers. The coat and its pattern are clipped to the body.

The window (`crates/pacha/src/stage/actor.rs`) plays the director's commands on this cat, moves it along the floor, and asks for as many images a second as it needs: up to 60 when it runs, 30 to 45 when it sits, about 20 when only its breath moves (`Cat::rest`). A test films each act and each passage from one to another, and fails when a point of the outline jumps (`crates/pacha-puppet/src/cat/tests.rs`).

The ball of yarn and the icons of the board are still SVG: `tools/draw.py` writes them in `skins/polite/`, the ball in three layers (under, strands, over), painted once, of which only the strands turn, the icons white and tinted when drawn.

```bash
python3 tools/draw.py write                       # the ball and the icons, after touching them up
python3 tools/draw.py film docs/readme            # the animations of the README (needs Pillow)

tools/cargo-capped.sh run --release -p pacha-puppet --example draw -- film /tmp/walk.png walk 24 0.05
                                                  # an act image by image, one every 0.05 s
tools/cargo-capped.sh run --release -p pacha-puppet --example draw -- coats /tmp/coats.png
                                                  # the 36 combinations
tools/cargo-capped.sh run --release -p pacha-puppet --example draw -- icon data/icons
                                                  # the application icon, one PNG per size: a test compares them with the drawing
```

The other pictures of the README, the bubble, the board and the settings in both themes, are photographs of the program at twice its size, on a transparent ground. The `pictures` scene ([below](#tests)) leaves four takes of each in `out/`, in its working folder, since the cat moves and blinks. The best one goes to `docs/readme/`, without its number:

```bash
PACHA_TEST_KEEP=1 tools/cargo-capped.sh test -p pacha --test desktop -- --ignored --exact pictures
```

### Languages

One file per language, `data/languages/<code>.json`, with the same keys: `phrases` (what the brain says, by tone, `polite` and `sober`), `format` (durations, quotes, lists), `ui` (the window's labels), and `language`, its name written in itself. French is the source language: a key missing from another language is said in French.

The tests check that each language has the keys of French, with the same `{variables}` (`crates/pacha-core/tests/spec/conductor/language.rs`), and that French has each key the window asks for (`every_key_the_window_asks_for_exists`, `crates/pacha/src/texts.rs`).

Adding a language, with a two-letter code (here `de`):

1. `data/languages/de.json`: the keys of French, the same `{variables}`, and `"language": "Deutsch"`.
2. Add it to `ALL` in `crates/pacha-core/src/languages.rs`, and to its size. It is the only list: the brain, the window and the settings page all read it. `every_language_file_is_in_the_list` fails when a file is not in it.
3. A round flag: a `"de"` arm in `design`, `crates/pacha-puppet/src/flags.rs`. `every_language_has_its_round_flag` fails without it.
4. In the tests of `crates/pacha-core/tests/spec`:
   - `LANGUAGE_FILES` in `conductor/mod.rs`, and its size,
   - the line of `brain/mod.rs` that takes `LANGUAGE_FILES` apart (one more `_`),
   - in `conductor/language.rs`: a test `de_same_keys_and_same_variables_as_french`, the codes listed in `same_keys_and_variables_as_french`, the names listed in `each_language_has_a_file_with_its_name_written_in_that_language`, and the `de_DE` case of `the_system_one_if_pacha_speaks_it_otherwise_english`, which expects English.
5. Three tests of `crates/pacha/src`, the others need no change:
   - the names listed in `languages_in_their_order_with_their_own_name`, `texts.rs`,
   - the controls of the settings page listed in `every_view_keeps_its_place_and_its_height`, `stage/tests/panel.rs`: one more flag,
   - the number of pictures in `the_page_loads_its_pictures_once`, `stage/tests/page.rs`.
6. The window draws with egui's own fonts, two of them for emoji, plus one Japanese system font: a script that neither covers needs work in `crates/pacha/src/fonts.rs`.
7. Outside the program: the desktop entries of `tools/package-deb.sh` (`Comment[de]`, `GenericName[de]`), the README and the user guide, which name the languages, and the scene that names the three flags, `crates/pacha/tests/desktop/languages.rs`: it still passes, without looking at the new one.

## Sounds

Real cats, free of rights (CC0 or public domain), taken from Freesound and Wikimedia Commons: steffcaffrey, tuberatanka, Mafon2, freemaster2, Adam Cuerden. Links and licences: [`data/sounds/SOURCES.md`](data/sounds/SOURCES.md). Mono WAV at 22,050 Hz, 253 KB in all, embedded in the program and played by the system's player (`pw-play`, else `paplay`, `afplay` on macOS, `PlaySound` on Windows, or the one named by `PACHA_SOUND_PLAYER`). Without a player, it stays silent, and `pacha status` says so.

```bash
python3 -I tools/sounds.py from FOLDER             # cut from the original files (see SOURCES.md)
python3 -I tools/sounds.py check                   # format, lengths, peaks, fades, size
python3 -I tools/sounds.py listen /tmp/sounds.wav  # all of them in a row: pw-play /tmp/sounds.wav
```

## Measured cost

Measured on 2026-12-30, release build, in an isolated GNOME test Shell drawing on the real graphics card (integrated AMD Radeon). The scene `cost` repeats the measurements (see [Tests](#tests)). As a percentage of **one** core (the machine has 8):

| Situation | Pacha | GNOME (compositor) | Xwayland |
| :-- | --: | --: | --: |
| Asleep | 5.5 to 6 % | 2 % | 1 to 1.5 % |
| Awake, no session | 6 to 7.5 % | 2 to 3 % | 1.5 to 2 % |
| A session between two turns | 8.5 % | 3 % | 2 % |
| A session at work | 10 % | 3.5 % | 2.5 % |
| One bubble | 13.5 % | 5.5 % | 4 % |
| Being petted | 10.5 % | 4 % | 2.5 % |
| Laser game | 11 to 12.5 % | 7 to 8 % | 3 % |
| Carrying | 11 to 12 % | 8 % | 3.5 % |
| Yarn game | 12 to 14 % | 6 % | 5 % |
| Yarn game, its nap | 7.5 % | 4 % | 2.5 % |

- **How**: the processor draws the whole cat, in 1.2 to 1.5 ms, and the graphics card shows the picture. After each picture, the engine looks ahead for the moment when a point of the cat will have moved enough to be seen (a third of a pixel, less for a slow movement), and the window sleeps until then: about 20 pictures a second curled up, 30 to 45 lying or sitting, 60 as soon as it moves its head or runs. The pictures follow a steady beat (`tempo.rs`), so none is missed in a long movement. A picture in which nothing has moved is not drawn again.
- **Where it goes**: 6 tenths of the time draw the cat, most of the rest is the window library. The figures change with what the cat does, so the quiet situations are measured over 2 minutes: while it washes or kneads, a few seconds can reach 10 to 12 %.
- **What takes clicks** follows the silhouette within a tenth of a second when it moves, twice a second otherwise.
- **The previous cat** (1.1.1), measured the same day by the same scene, cost 0.8 to 1.3 % in the quiet situations and 2.5 to 7 % in the others: it was a set of still layers, and stayed still most of the time.
- **The ball of yarn** is three layers painted once and turned by the graphics card. While the cat juggles or nibbles, its window stays still. A forgotten game ends in a nap after about 3 minutes.
- **Memory**: 27 MB of its own, stable after a game and a carry.
- **Size**: a package of about 4 MB, 10 MB installed (253 KB of it sounds, 743 KB the two emoji fonts). **Building** the release build: 1 min 30 s and 2.2 GiB the first time, 40 s to 1 min afterwards.
- `{"life": "calm"}` spaces out idle movements, `{"life": "frozen"}` removes them and draws nothing at rest.

## Known limits

- Several screens: Linux only, side by side, only a screen scale of 1 has been tried.
- On Linux, the program goes through X11 (XWayland in a Wayland session): that is where a window chooses its place and stays in front of the others.
- The end of a permission wait is read from Claude Code's registry, which is not documented.
- On a real Claude Code session, a hook has answered a permission and a question, but it was a test hook, not the cat. Reading the notification follows the documentation. Sessions from VS Code and from the desktop app have not been checked on a real session yet.
- The cat looks up the process of the hook before it shows a card. A hook in a container that shares the exchange folder looks gone: no card, the question is only asked where the session runs. A process number taken over by another program looks alive: the bubble can then say “Allowed” although nobody waits.
- When the system cannot say whether a program still runs (Linux without `/proc`, `ps` failing on macOS, access refused on Windows), the cat takes it for alive, so a session that ended without a word stays on the board until a later look succeeds or its record in Claude Code's `sessions/` folder is removed.
- On a disk that shows every folder as open to anyone (a Windows drive under WSL, some network shares), the exchange folder is refused: with your home folder there and no `XDG_RUNTIME_DIR`, the cat does not start.
- A hook that runs as another user, such as root in a container, finds a folder that is not its own and leaves: its events never reach the cat.
- Some emoji are in none of the fonts: a box in a bubble, their code on a card.
- A file that runs but is not in the list of scripts (`.py`, `.js`, `package.json`, the `.yml` of a CI) is shown as a text to read, and so is a script that an MCP tool writes in a field such as `content`. There, a dash or a curved quote is bare, and a typed `‹–›` looks like a mark of ours.
- In `https://github.comのevil`, what follows `.com` is taken for the rest of a Japanese sentence and stays as it is. With a `/`, a port or one more dot behind, it is a code.
- In a command, the host of an address that is not written with its scheme and its slashes in one piece (`curl é.fr/i`, `https:раскет.com`), or that comes after a comma and a blank, is shown as any other word.
- A name with its accents written apart reads like the same name with whole letters. macOS writes such names every day, so a card does not tell the two files apart.
- In an edit, a Korean letter written in parts, or a few letters such as `ў`, read like the whole letter and show no code.
- In an edit of a script, a tab is two spaces when the `<<-` is in a part of the file that the edit does not hold.
- On Windows, a path that starts with `~\` is taken for one in the home folder, so its card names no folder. What Claude Code does with it has not been checked.
- The test of the look-alikes uses egui's fonts and Noto Sans CJK, not the Japanese fonts of Windows and macOS. Kanji and hangul are left out of that test.
- In a command, a kanji or a kana in daily use that looks a little like an ASCII character (`工`, `十`, `ヘ`) stays as it is.
- In a command, a whole word of letters that look Latin (the Cyrillic `хор`) stays as it is when no Latin letter is beside it.
- A long folder is cut in its middle with `…`, and no line says it.
- “Allow” works on a card that says it is cut.
- A cat killed while it creates Claude Code's `settings.json`, where there was none, can leave half a file.
- Discreet mode is switched by hand.

## Tests

```bash
tests/run-all.sh                  # everything, lightest first (--no-shell to stop before the test Shell), fails without cargo

tools/cargo-capped.sh test                  # the whole workspace
tools/cargo-capped.sh test -p pacha-core    # one crate
tests/native/test.sh              # the program's commands, without a screen, in a fake home folder
tests/package/test.sh [PACKAGE]   # the .deb package, unpacked, not installed, and the licences it carries
tests/apt/test.sh                 # the apt repository, with throwaway keys and packages: read by apt from a temporary folder, without sudo
tools/check-targets.sh            # type check for Windows and macOS

tools/cargo-capped.sh test -p pacha --test desktop -- --ignored --test-threads=1
                                  # the program on a real desktop, scene by scene, in a GNOME Shell of its own
tools/cargo-capped.sh test -p pacha --test desktop -- --ignored --exact yarn
                                  # one scene
```

The tests of the workspace, by crate:

| Crate | Tests | What they hold |
| :-- | --: | :-- |
| `pacha-core` | 1,616 | The brain, driven from outside in `crates/pacha-core/tests/spec` (1,583) and beside the code (33). Many come from the core of 0.9. The `*_paths` and `*_guards` files pin single lines, where changing one failed no other test. |
| `pacha` | 379 | The window without a screen, the commands, the texts, the ball (359), and the hook as a real process, in `crates/pacha/tests/hook.rs` (20). |
| `pacha-desk` | 190 | Files, watches, processes, requests, sounds, the connection to Claude Code, in temporary folders. |
| `pacha-puppet` | 23 | The cat: from any act to any other without a jump, inside its window, its paws still on the ground, no movement seen to jump between two images, no more images than it needs. The coats, the flags, the icons. |

The scenes are in `crates/pacha/tests/desktop/`, one file each, listed in its `main.rs` with their screens and the time they may take. A plain `cargo test` leaves them out. They need `gnome-shell`, `dbus-run-session` and `systemd-run`.

| Scene | What it plays |
| :-- | :-- |
| `everyday` | The start, a session from its first message to its end, petting, what the cat costs at rest, the Japanese font. |
| `settings`, `languages` | The size of the cat changed live, the settings page, the themes, the auto close. The three languages. |
| `laser`, `clicks` | The laser, climbing, its cost. The board shown whole, the laser started at once. |
| `connect`, `answers` | The “Connect” bubble. A permission and a question answered from the bubble, end to end, the card scrolled with the wheel. |
| `nickname` | The pencil, the keyboard, Enter, a click in another window, the name kept after a restart. |
| `two_screens`, `lost_screen` | The cat's place, the laser and the hand from one screen to the other. A screen turned off, then given back, also during a yarn game. |
| `yarn` | The board, clicks through the ball, the end by a click or a bubble, never off the screens nor frozen, the ball in front of the cat, its window still while it plays on the spot, its nap. |
| `carry` | Picking up, putting down, the laser and the yarn game, filmed image by image: never a doubled cat. |
| `cost` | A measurement: each situation, thread by thread ([above](#measured-cost) for the last numbers). |
| `showreel` | A film of the program, for `tools/film.py`. |
| `pictures` | The photographs of the README, light and dark. |

Each scene starts a second GNOME Shell, apart from your session (its own bus, settings, folders and home), without a window on your screen, capped at 900 MB and in time, one at a time. The mouse and the keyboard go through the Shell's remote desktop, the pictures through its screenshots (`bus.rs`, a small D-Bus client). There the cat has a fake sound player that writes the sounds down instead of playing them: your real settings are never touched. `PACHA_BINARY` plays another program than the one just built, `PACHA_TEST_KEEP=1` keeps the working folder, with its pictures and its traces.

Coming from 0.9, a user can notice that:

- Petting the cat no longer hides a permission card. In 0.9 it marked the session as seen.
- “Seen”, “All seen”, `pacha seen`, and a permission bubble without a card that closes hand the question back to Claude Code at once. 0.9 kept the hook waiting, up to 590 s.
- After an answer, the next session's card shows on time even if the mouse stays where it clicked, and a permission bubble without a card no longer stays under the mouse when a card waits behind it. In 0.9 that card waited until the mouse moved, up to 590 s.
- A click begun in the first half second is ignored on “Seen”, on a card, and on “Connect”, “Update” and “Later”. 0.9 took it.
- A game started while the cat lands begins when the landing ends. In 0.9 the ball of yarn froze, and the laser ran during the landing then stopped.
- A card shows every field of the request, the empty ones included (except a few options left at `false`), and what leaves the sandbox comes first. 0.9 left out the empty fields, and those of a command, an edit or a written file that it did not know.
- A card shows the folder where a command runs or a relative path starts, and a question's card says what each answer means. 0.9 showed neither.
- A character that cannot be seen is written `‹U+202E›`, where 0.9 wrote `\u202e`, and many more are written so, those that could pass for another one included.
- A request over 250,000 characters, up to 1,000,000 bytes, gets a shortened card that says so. 0.9 cut the file in the middle, and the card had buttons but no text.
- A command, or what is written in a file, stands on a ground of its own.
- The rest of a line too long for the card is set in, with a line in the margin, and a chevron says that the card goes on.
- The bubble says when an answer did not reach Claude. 0.9 said it was done, whatever became of it.
- `pacha start` waits for the cat to run before it says so, and `pacha` and `pacha start` name a folder that stops it. 0.9 said “The cat is started again.” as soon as it had launched it.
- `pacha stop` says that the cat is stopped once it has left, and exits with 1 if it is still there after 5 seconds. 0.9 answered at once, and a `pacha start` right after it started nothing.
- An exchange folder that is a link, or that anyone can replace, is refused and the cat does not start. 0.9 did not look.
- Many emoji are drawn, in one colour. 0.9 had no emoji font.

In the files and logs:

- `state.json` and `health.json` no longer hold what a permission asks for. 0.9 wrote the command in both.
- Times written to disk are whole milliseconds (see [the switch](#the-switch-100), point 2).
- A key shaped like an index (`"0"`, `"12"`) in a file read back and rewritten (`prefs.json`, `names.json`) keeps its place, where 0.9 sorted it first. Real session ids are UUIDs with dashes.
- A lone half of a surrogate pair (`\ud800`) in a file read back and rewritten, or made by cutting `lastError` at 300 units (`health.json`), is written as U+FFFD, where 0.9 wrote it escaped.
- The depth of JSON has a fixed bound (see [the switch](#the-switch-100), point 3).

### What the brain's caller does

`Brain::start` takes the host and the time, `handle` one `Input`, `poll_output` gives back what to do, `next_deadline` says when to call again, `probe` reports the brain's state and `stop` ends it. The brain has no clock and no thread: the time comes with every call.

What the types make impossible, and who translates it:

| Case in the core of 0.9 | Rust | Who | Test |
| :-- | :-- | :-- | :-- |
| `decide` with a value that is neither `allow` nor `deny` | impossible | the window: `Action::Decide` carries a `Verdict` | the compiler refuses the case |
| an unknown action, `action(null)` | impossible | the window: `Outcome.actions` is a `Vec<Action>` | the window's rename tests compare `Action`s |
| mistyped values (`quiet`, `sound`, `discreet`, `coat`, `pattern`, `closeMs`, `home`, `rename`, `volume`) | impossible | the window builds each `Action` from its own types | `the_game_field_reaches_the_brain_typed`, the rename tests |
| an unknown gesture | impossible | the window: two calls, `Gesture::Pet` and `Gesture::Hover` | the compiler refuses the case; `a_pet_purrs_out_loud` bounds the petting |
| `bubbleClosed` with a negative id | impossible | the window: `Action::BubbleClosed` carries the brain's `u64` | `a_closed_bubble_is_named_by_its_brain_id` |
| a pointer coordinate that is not finite | `x` absent, `y` 0, as JSON would | the brain | `a_pointer_coordinate_that_is_not_finite_reads_like_json` |
| `setupStatus` outside the four values | `Wiring` | the desk, through `setup::wiring` | `the_desk_reads_the_wiring_of_the_settings_it_is_given` |
| `processInfo` giving anything but an object | `Option<ProcStat>` | the desk | `a_process_state_is_read`, `a_process_state_can_also_be_asked_from_ps` |
| `Settings::read` giving `None`, a restore into an engine in use, a registry file name above 2^53 | `unreadable cat data files`; a new engine, at `start` only; `u64` | the conductor | `with_incomplete_shipped_settings_it_does_not_start` (the first case) |
| a request id outside `[a-z0-9-]{1,64}` | refused | the desk, through `request::write_reply`; the conductor counts the error | `replies_are_written_where_the_hook_waits_and_bad_ids_are_refused` |
| `watch.cancel`, `view.destroy` or `platform.stopped` throwing | `unwatch` without an error; `Destroy` and `Stopped` are outputs | the desk | `unwatching_twice_is_harmless` |
| a view without `applyPrefs`, a minimal platform | not applicable | none | none |
| a bounded read | cuts in the host's unit | the desk: bytes, then `from_utf8_lossy` | `files_are_read_written_and_listed` (cuts in the middle of an `é`) |
| `has_setup` | `true` | the desk | `the_real_desk_hooks_up_through_setup` |

Also the caller's:

- The timers: once `next_deadline()` has come, call `handle(Input::Timer, now)` while `next_deadline() <= now`, at most 50 rounds, as `cat.rs` does. Each call rings only the alarms that were due when it started.
- The changes: one change per `Input::Changed`, in the order they arrived, as `cat::pump` sends each change on its own. The order of the continuations relies on it.
- The time: `now` is the wall clock, in whole milliseconds since the epoch. It is written into `state.json`, `names.json` and `health.json`, and `next_deadline` is on the same timeline.
- A `Host::watch` that fails returns `cannot watch <folder>`, the message of 0.9 (`watch.rs` adds its reason after a colon; `Memory` says `simulated failure: watch <folder>`).
- `read_bounded` and `read_tail` cut in the host's unit (`Memory` in UTF-16 units, the real desk in bytes, then `from_utf8_lossy`), and `has_setup` is `true` for the real desk.

## The switch (1.0.0)

Since 1.0.0 the brain is in Rust too, and the program embeds no other language. Apart from what a user can notice, listed above, it follows what 0.9 did, except in these places:

1. **`view: create` and `view: applySettings`** in the trace carry only `height`, `marginRight` and `marginBottom`, no longer the whole merged settings map. The window reads no more, and the Shell scenarios read nothing there.
2. **Times written to disk are whole milliseconds** (`state.json`, `seenAt` in `names.json`, `health.json`, the marker); 0.9 wrote fractional ones. 0.9 files are read back (`files_left_by_0_9_2_are_read`): a fractional `seenAt` is kept as it is (`f64`), a fractional time in `state.json` is floored (`Millis::from_f64`). Going back to 0.9 works too: 0.9.2 reads a whole-number time like any number. `crates/pacha-core/tests/data/read-by-0.9/` holds `state.json`, `names.json` and `prefs.json` as a stopped brain left them and 0.9 read them back, and `a_stopped_brain_leaves_the_bytes_0_9_reads` (`crates/pacha-core/tests/spec/conductor/downgrade.rs`) compares the brain's files with them byte for byte: when it fails, what 0.9 would read has changed, so check a return to 0.9 by hand before freezing new bytes.
3. **The depth of JSON has a fixed bound,** `JSON_DEPTH` = 600, where that of 0.9 depended on its stack. Past it, the file counts as broken in both cases (between 601 and 4,581 levels, 0.9.2 read a file whole and 1.0.0 counts it as broken: an event is salvaged as partial, and a request is filed without `pacha_request`, so it gets no card, only the plain permission bubble, which can name the tool but has no command and no answer button). The rule for 600: the largest hundred, at most 4,500, for which every depth test passes with its thread temporarily set to 320 KiB, then never below 128. 320 KiB is 5/8 of 512 KiB, which leaves room for the 32 bytes of shadow space the Windows x64 calling convention reserves per call and for its stack probes; the committed tests run in a 512 KiB thread, half of Windows' 1 MiB main thread. The tests of `crates/pacha-core/tests/spec/depth.rs` prove the bound, the last one running a whole brain fed settings, prefs, names, state, a personal language file, the Claude Code status file, a registry entry, a deep `AskUserQuestion` and a deep non-Bash `PermissionRequest`, each at the bound, plus a live settings reload. The hook reads requests with the same bound (`request::read_payload`): in 0.9.2, a request deeper than 128 levels got no card.
4. **`list` no longer returns the size,** which the conductor never read.
5. **`ppid` is read on 32 bits.** A Linux pid fits in 22 bits, macOS's and Windows' in 32.
6. **The wake-up is counted in whole milliseconds** from wall-clock deadlines, instead of monotonic alarms with a fractional delay. The brain already rounds the director's deadline up: the wake-up is never early.

### Gaps kept

- The brain counts and cuts text in UTF-16 units, as 0.9 did.
- `HostError` is a message, not a type of its own for each failure: its text is what `health.json` keeps.
- The number of a bubble is a plain `u64`, where sessions and requests have a type (`SessionId`, `RequestId`).

## Checks

Rust is pinned in `rust-toolchain.toml` (1.100.0, minimal profile, with rustfmt and clippy): rustup installs that version on first use, the same here and on GitHub.

```bash
cargo fmt --all --check                   # the format, nothing compiled
tools/cargo-capped.sh clippy --workspace --all-targets --locked -- -D warnings
                                          # the lints, on Linux
PACHA_CHECK=clippy tools/check-targets.sh "windows macos" -p pacha -p pacha-desk -p pacha-puppet -p pacha-core --all-targets --locked -- -D warnings
                                          # the same lints for Windows and macOS
cargo deny check                          # the dependencies: advisories, licences, sources (cargo install cargo-deny --locked)
```

`.github/workflows/check.yml` runs the format check (on Linux), the lints and the tests on Linux, Windows and macOS, and `cargo deny`, at every push to `main` and on every pull request. Another branch is checked on demand: `gh workflow run check.yml --ref <branch>`. Its actions are pinned by commit hash, each step's name giving the version that hash is.

The lints are set once for the workspace, in `Cargo.toml`: clippy's `pedantic` group, no `unwrap`, `expect`, `panic` or indexing outside the tests, and `unsafe` refused. Where the code departs from them, an `#[expect(…, reason = "…")]` says why, and it turns into an error the day it is no longer needed. What remains:

- The whole of `pacha` and of `pacha-puppet`: casts between integers and floats, the pixel geometry being in `f32`.
- `Stage`, `Game`, `Bubble` and `Outcome` in the window, and three structures of the core: many booleans, because they are independent facts and not the steps of one thing.
- `unsafe`, in the system modules only (see [ARCHITECTURE.md](ARCHITECTURE.md#unsafe)).
- Exact comparisons of floats, where the brain compares numbers as 0.9 did.
- A few single functions, each with its reason.
- Tests and examples: `unwrap`, `expect` and `panic`, since a failed step fails the test.

The dependencies (`deny.toml`): known vulnerabilities and yanked versions refused, permissive licences only (the fonts egui bundles add the OFL and the Ubuntu font licence, for that crate alone), crates.io as the only source.
