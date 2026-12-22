# Pacha: development

What the [README](README.md) does not say: building, how it is made, the sounds, what the cat costs, its limits, its tests and its checks.

## Building it yourself

You need Rust (`rustup`). Here it lives in `~/.cargo`, without touching the shell profile files.

```bash
tools/cargo-capped.sh build --release -p pacha    # cargo under a memory cap (3 GiB), one build at a time
target/release/pacha                              # started from a terminal, it detaches and gives the prompt back
target/release/pacha run                          # or in the foreground, to see its messages (PACHA_TRACE=1: its trace)
tools/package-deb.sh                              # the package: dist/pacha_<version>_amd64.deb
```

`PACHA_MEMORY` (3G by default) and `PACHA_JOBS` (4) change the cap and the number of parallel jobs. The package's build is compiled separately (`target/package`), with the paths of your home folder removed from the program. `PACHA_BINARY` packages an already built program instead, `PACHA_PACKAGE_OUT` changes the output folder. The package's `copyright` file gives Pacha's own licence ([LICENSE](LICENSE)), then the sound sources, then the licence of every crate compiled into the program, the fonts egui draws with included: `tools/notices.py` finds them with `cargo tree` and takes the texts each crate ships; a font whose crate leaves out its licence finds it in `data/licenses/`.

Without the package, `pacha install` does the hookup by hand: it copies the program to `~/.local/share/pacha/` and adds it to Claude Code's settings (`--dry-run` shows what would be done, `--autostart` starts it with the session). `pacha uninstall` undoes everything. If your Claude Code settings live elsewhere (`CLAUDE_CONFIG_DIR`), run `install` from a terminal that knows this variable: the folder is remembered for the cat started with the session.

<details>
<summary><b>On Windows and macOS</b></summary>

<br>

The code is written for all three systems. Outside Linux, **it has never been run**. `tools/check-targets.sh` puts it through the compiler's type check for Windows and for macOS, and through the lints with `PACHA_CHECK=clippy`: this proves that each system's own code is well written, not that it behaves well. It needs both targets once, `rustup target add x86_64-pc-windows-gnu aarch64-apple-darwin` run in the repository, and fails when one is missing.

- The window: transparent, borderless, above the others, out of the taskbar, against the taskbar (Windows) or the Dock (macOS). On macOS, no Dock icon, no menu bar, on every desktop.
- A single screen, the main one: carrying happens there, and the laser too.
- `install`: on Windows, the event script is written without a shell, and the status line is not wrapped (no quota, no context).
- Autostart: the registry "Run" key (Windows), `~/Library/LaunchAgents` (macOS).
- Sounds: `PlaySound` from memory on Windows, `afplay -v` on macOS.

Expected limits: the cat's whole window receives the mouse, clicking it can give it the keyboard, an unsigned executable triggers a warning (SmartScreen, Gatekeeper). On GitHub, `.github/workflows/check.yml` lints and tests the program on all three systems, and `build.yml` builds it for each release.

</details>

## How it is made

- **`crates/pacha-core/`** (`pacha-core`) is the brain: it decides and orchestrates, without reaching the system itself. It holds JavaScript's rules it follows (`js`), the text helpers, durations and the clock, the settings, and the reading of the registry, the status line, processes and hook events; the engine (`engine`: the sessions, the bubbles, the quota, the requests and their answers, the snapshot); the ball of yarn's roll (`yarn`: it slows down, bounces off the outer edges and a higher screen's step, falls from a lower one's); the director (`director`: the cat's attitudes and movements, idle life, sounds, the laser game on a stepped floor, the yarn game, and carrying); the conductor (`conductor`: the startup, rereading the disk, the settings, failures, and its scheduler); the `Host` port (`host`), the in-memory host (`memory`) and the brain (`brain`). `crates/pacha-core/clippy.toml` refuses it the clock, files, environment variables and processes, and its `lib.rs` forbids `unsafe`.
- **`crates/pacha-desk/`** (`pacha-desk`) is the system and the host of the brain:
  - access to the system: files (`files.rs`), folders (`paths.rs`), watches (`watch.rs`), processes (`process.rs`) and the clock (`clock.rs`), put together as the brain's `Host` by `desk.rs`,
  - the loop (`cat.rs`): it feeds the brain the changes, timers and window actions, and hands the window what the brain says,
  - the hookup to Claude Code (`setup.rs`), the answers given from the bubble and the reading of requests (`request.rs`) and the startup (`startup.rs`).
- **`crates/pacha-puppet/`** (`pacha-puppet`) holds:
  - the puppet (`skin.rs`, `anim.rs`), its painting (`paint.rs`, also the ball of yarn's three layers) and its coats (`coat.rs`),
  - the choice of a sound player (`sound.rs`),
  - the window's labels in the cat's language (`texts.rs`) and the language flags (`flags.rs`).
- **`crates/pacha/`** holds:
  - the window (`stage.rs`), the screens and their floor (`floor.rs`, `monitors.rs`), the yarn game's windows (`yarn.rs`: the cat's own window, which follows it without ever changing size, and the ball's small window, which lets clicks through, follows the ball when it rolls and stays still while it plays on the spot, never moving while the ball changes place inside it, since the compositor may show a new image before the move; the contact points for juggling, read from the puppet),
  - the X11 input shape (`shape.rs`, `PACHA_SHAPE=off` disables it), the Japanese font (`fonts.rs`), the voice (`voice.rs`) and the commands (`cli.rs`, `hook.rs`).

  The window decides nothing, and sleeps when nothing moves.
- A game started while the cat lands (the 250 ms after it is put down) is accepted at once and begins when the landing ends: until then no ball is thrown or drawn, and the cat does not run after the laser. Stopped before that, it leaves nothing pending.
- A window must never be entirely off the screens: Xwayland then gives it one frame a second, and since the ball is drawn in the same loop as the cat, the whole program would freeze for about a second (seen on 2026-12-04, past an outer edge and in the gap under a smaller screen). The ball never leaves the screens and rolls on the floor under it, and the program brings back any window whose center would be off every screen.
- Answering from the bubble: Claude Code's `PermissionRequest` hook is the only synchronous one (`pacha hook --wait`, no `async`, `timeout` 600 s); a connection made before 0.7.0 calls plain `pacha hook`, which never waits, and the bubble keeps only “Seen”. While the cat runs, `pacha hook --wait` tags the event with a request id (`pacha_request`), drops it in `events/` as usual, then waits up to 590 s for `requests/<id>.json` in the runtime folder (private, 0700). The brain keeps the request with its session and shows a decision bubble; a click becomes a `reply` effect that the host writes to that file, and `pacha hook` prints Claude Code's decision (`allow`, `deny` with `interrupt`, or the menu's `answers`). The card shows control characters as escapes (`\x1b`) and says when it is cut. On a card, a press on an answer or on “Seen” must begin at least 0.5 s after the card is on screen. The brain never keeps a request whose bubble is neither shown nor queued: it writes `gone`. That happens when the session moves on (answer given where it runs) or ends, when the card is marked seen, when a permission bubble without a card closes, in quiet mode, when the request arrives just after its session ended, when it expires (`requestWaitMs`) and when the cat stops. On `gone`, or with no answer in time, the hook prints no decision and, if the cat still runs, drops a `RequestEnd` event, which removes a bubble still waiting for that request. `PACHA_REQUEST_WAIT_MS` shortens the wait for the tests.
- The truth is on disk: the state is rebuilt at each start, what happened during an absence is not retold, only the sessions still waiting get their bubble.

### The cat's drawing

A puppet of 19 parts (head, ears, eyes, mouths, body, legs, three tail segments), each with its pivot. `tools/draw.py` is the source of the drawing (parts, patterns, coats), `skins/polite/moves.json`, written by hand, describes poses and animations. The program replays them as they are, and its tests compare its computations with the mock-up's. On screen, the parts' layers are painted once then assembled by the graphics card (`crates/pacha-puppet/src/paint.rs`, `Sprites` and `assemble`), and a test checks that the assembly looks like the vector drawing, pose by pose. The ball of yarn is drawn the same way: `tools/draw.py` writes `skins/polite/yarn.svg` in three layers (under, strands, over), painted once, and only the strands turn. So are the board's icons (`skins/polite/icons.svg`: laser, ball, basket, all seen, settings, quit, check, back, pencil; the last six are white and tinted when drawn).

```bash
python3 tools/draw.py write                       # after touching up the drawing
python3 tools/draw.py sheet /tmp/poses.png        # all the poses side by side
python3 tools/draw.py film walk /tmp/walk.png     # an animation frame by frame
python3 tools/draw.py gifs docs/readme            # the animations of the README
python3 tools/draw.py coats /tmp/coats.png        # the 36 combinations
python3 tools/draw.py icon /tmp/icon              # the application icon
python3 tools/draw.py reference crates/pacha-puppet/tests/data/story.json   # after a change to moves.json
```

Then rebuild: the drawing is embedded in the program.

### Languages

One file per language, `data/languages/<code>.json`, with the same keys: `phrases` (what the brain says, by tone, `polite` and `sober`), `format` (durations, quotes, lists), `ui` (the window's labels), and `language`, its name written in itself. French is the source language: a key missing from another language is said in French.

The tests check that each language has the keys of French, with the same `{variables}` (`crates/pacha-core/tests/spec/conductor/language.rs`), and that French has each key the window asks for (`every_key_the_window_asks_for_exists`, `crates/pacha-puppet/tests/spec/languages.rs`).

Adding a language, with a two-letter code (here `de`):

1. `data/languages/de.json`: the keys of French, the same `{variables}`, and `"language": "Deutsch"`.
2. Add it to the four lists of the program, and to their sizes:
   - `LANGUAGES` in `crates/pacha-core/src/conductor/config.rs` (what the brain accepts),
   - `builtin::LANGUAGES` in `crates/pacha-puppet/src/lib.rs` (the window's labels and the flags offered),
   - `LANGUAGES` in `crates/pacha-desk/src/files.rs` (the file the brain reads),
   - `LANGUAGE_VALUES` in `crates/pacha/src/stage.rs` (what the window accepts from the brain).
3. A round flag: a `"de"` arm in `design`, `crates/pacha-puppet/src/flags.rs`.
4. In the tests of `crates/pacha-core/tests/spec`:
   - `LANGUAGE_FILES` in `conductor/mod.rs`, and its size,
   - the line of `brain/mod.rs` that takes `LANGUAGE_FILES` apart (one more `_`),
   - in `conductor/language.rs`: a test `de_same_keys_and_same_variables_as_french`, the codes listed in `same_keys_and_variables_as_french`, the names listed in `each_language_has_a_file_with_its_name_written_in_that_language`, and the `de_DE` case of `the_system_one_if_pacha_speaks_it_otherwise_english`, which expects English.
5. The names listed in `languages_in_their_order_with_their_own_name`, `crates/pacha-puppet/tests/spec/languages.rs`.
6. To cover it too, add it to the window tests of `stage.rs` that loop over `"fr", "en", "ja"`.
7. The window draws with egui's own fonts, plus one Japanese system font: a script that neither covers needs work in `crates/pacha/src/fonts.rs`.
8. Outside the program: the desktop entries of `tools/package-deb.sh` (`Comment[de]`, `GenericName[de]`), and the README, which names the languages and counts the flags.

## Sounds

Real cats, free of rights (CC0 or public domain), taken from Freesound and Wikimedia Commons: steffcaffrey, tuberatanka, Mafon2, freemaster2, Adam Cuerden. Links and licences: [`data/sounds/SOURCES.md`](data/sounds/SOURCES.md). Mono WAV at 22,050 Hz, 253 KB in all, embedded in the program and played by the system's player (`pw-play`, else `paplay`, `afplay` on macOS, `PlaySound` on Windows, or the one named by `PACHA_SOUND_PLAYER`). Without a player, it stays silent, and `pacha status` says so.

```bash
python3 -I tools/sounds.py from FOLDER             # cut from the original files (see SOURCES.md)
python3 -I tools/sounds.py check                   # format, lengths, peaks, fades, size
python3 -I tools/sounds.py listen /tmp/sounds.wav  # all of them in a row: pw-play /tmp/sounds.wav
```

## Measured cost

Measured on 2026-12-01, release build, in an isolated GNOME test Shell drawing on the real graphics card (integrated AMD Radeon), `tests/shell/cost.js` repeats the measurements. As a percentage of **one** core (the machine has 8):

| Situation | Pacha | GNOME (compositor) |
| :-- | --: | --: |
| Asleep | 0.6 % | 0.4 % |
| Idle, awake (blinks, tail) | 0.6 to 0.8 % | 0.8 % |
| One bubble | 2 to 2.5 % | 2 % |
| Being petted | 4 % | 3 % |
| Laser game, one screen | 5.7 % | 6 % |
| Laser game, two screens | 5.4 % | 9 % |
| Carrying | 4.5 % | 5 to 7 % |
| Yarn game, running after the ball | 6 to 7 % | 5 to 7.5 % |
| Yarn game, juggling or nibbling on the spot | 5.1 to 5.4 % | 5.2 to 5.5 % |
| Yarn game, its nap | 0.7 to 0.9 % | 0.6 to 0.8 % |

- **How**: each layer of each part of the cat is painted once, at twice the screen size, then at each frame the graphics card assembles them (one quad per layer). The processor only computes where the 19 parts go: 0.1 to 0.4 ms per frame, against 3 to 4.4 ms when it repainted the whole vector drawing (before 2026-12-01: laser 17 %, petting 13 %, idle 2 to 3 %). The cat's silhouette (what receives clicks) is only repainted at the end of a movement, or twice a second during a movement outside the game.
- **Several screens**: nothing more for Pacha, GNOME composes a bigger window during the laser and carrying.
- **The yarn game** (measured on 2026-12-04 and 2026-12-05, release build, against the laser in the same runs): while the cat runs after the ball, each move of its window makes it draw again at the compositor's pace, so it costs about what the laser costs, even though the windows are small. On the spot, the ball's window stays still and the ball is three layers painted once and turned by the graphics card: juggling 5.4 % + 5.4 % (8 % + 7.8 to 7.9 % when the window followed the ball, measured back to back twice on 2026-12-05), nibbling 5.1 % + 5.2 to 5.5 % (5.5 to 5.7 % + 5.7 to 5.9 % before). Asleep against its ball, it costs what the sleeping cat costs: a forgotten game ends there after about 3 minutes.
- **Memory**: 27 MB of its own (1 MB of it for the layers), stable after a game and a carry.
- **Size**: a 3.3 MB package, 8.8 MB installed (253 KB of it sounds). **Building** the release build: 1 min 30 s and 2.2 GiB the first time, 40 s to 1 min afterwards.
- `{"life": "calm"}` spaces out idle movements, `{"life": "frozen"}` removes them.

## Known limits

- Several screens: Linux only, side by side, only a screen scale of 1 has been tried.
- On Linux, the program goes through X11 (XWayland in a Wayland session): that is where a window chooses its place and stays in front of the others.
- The end of a permission wait is read from Claude Code's registry, which is not documented.
- The permission request and the notification have not been observed on a real session, reading them follows the documentation. Sessions from VS Code and from the desktop app have not been checked on a real session yet.
- Discreet mode is switched by hand.
- On Windows and macOS, during a yarn game, the cat's whole window rectangle takes clicks, not only the cat.

## Tests

```bash
tests/run-all.sh                  # everything, lightest first (--no-shell to stop before the test Shell), fails without cargo

tools/cargo-capped.sh test        # the whole workspace (1,305 tests): the program, then pacha-core (below);
                                  #   only the program: test -p pacha -p pacha-desk -p pacha-puppet.
                                  #   The program (300): `pacha` (147: window, bubble, settings, screens, floor, font, veil, voice, yarn,
                                  #   board and nicknames 138, the hook 8, the numbers 1), `pacha-desk` (89: desk 17, host 8,
                                  #   loop 9, answers and reading of requests 11, startup 10, installer and hookup 34) and
                                  #   `pacha-puppet` (64: puppet, ball and icons 38, languages and flags 9, coats 6, sounds 11)
tools/cargo-capped.sh test -p pacha-core
                                  # the brain (1,005: 32 in the library, 973 in `tests/spec`), many of them ported from the
                                  #   JavaScript core of 0.9:
                                  #   - 96: reading what Claude Code leaves, the settings, the text shown
                                  #   - 28: the rules kept from JavaScript, the clock, the random draws
                                  #   - 270: sessions, bubbles, requests and quota (the engine)
                                  #   - 22: how the ball of yarn rolls
                                  #   - 376: how the cat moves and plays (the director)
                                  #   - 163: start, rereading the disk, settings and failures (the conductor)
                                  #   - 33: the whole brain, from what the window sends to what it gets back
                                  #   - 14: the `Host` port and the in-memory host
                                  #   - 3: deeply nested JSON, in a 512 KiB thread
                                  #   About 230 of the director's and the conductor's (the `*_paths` and `*_guards`
                                  #   files) pin single lines: most were written because changing one failed no test
tests/native/test.sh              # its commands, without a screen, in a fake home folder (62)
tests/package/test.sh [PACKAGE]   # the .deb package, unpacked, not installed, and the licences it carries (34)
tools/check-targets.sh            # type check for Windows and macOS

tests/shell/run.sh tests/shell/native.js --x11=pacha              # the program, its idle cost, the Japanese font (27)
tests/shell/run.sh tests/shell/native-settings.js --x11=pacha     # settings, page, auto close, languages (39)
tests/shell/run.sh tests/shell/native-game.js --x11=pacha         # the laser, climbing, its cost (26)
tests/shell/run.sh tests/shell/native-clicks.js --x11=pacha --screens=1920x1200
                                  # the board shown whole, the laser started at once (12)
tests/shell/run.sh tests/shell/native-hookup.js --x11=pacha       # the "Connect" bubble (9)
tests/shell/run.sh tests/shell/native-decide.js --x11=pacha       # answering from the bubble, end to end, the card scrolled with the wheel, and the settings switches (12)
tests/shell/run.sh tests/shell/native-rename.js --x11=pacha --x11=Gjs
                                  # a session's nickname: the pencil, the keyboard, Enter, a click in another window, kept after a restart (14)
tests/shell/run.sh tests/shell/bench-screens.js --screens=1280x720,1024x768
                                  # the two-screen bench itself (2)
tests/shell/run.sh tests/shell/native-screens.js --x11=pacha --screens=1280x720,1024x768
                                  # two screens: placement, the laser from one screen to the other, carrying (19)
tests/shell/run.sh tests/shell/native-yarn.js --x11=pacha --screens=1280x720,1024x768
                                  # the yarn game: board, clicks through the ball, end by a click or a bubble,
                                  #   never off the screens nor frozen, the shape after a turn, the ball's window still
                                  #   while it plays on the spot, its nap (25)
tests/shell/run.sh tests/shell/native-screen-removed.js --x11=pacha --screens=1280x720,1024x768
                                  # a screen disabled then restored: the cat follows it, also during a yarn game (8)
tests/shell/carry-filmed.sh       # picking up, putting down, the laser and the yarn game, filmed frame by frame: never a doubled cat
PACHA_BINARY=target/release/pacha tests/shell/run.sh tests/shell/cost.js --x11=pacha
                                  # the cost, situation by situation, thread by thread (a measurement, not a test)
```

`tests/shell/run.sh` starts a second GNOME Shell, apart from your session (separate bus, settings and folders), capped at 900 MB and in time (`PACHA_TEST_TIMEOUT`, 90 s by default), one at a time. `--screens=…` gives it several virtual screens, `PACHA_TEST_KEEP=1` keeps its working folder. There the cat has a fake sound player that writes the sounds down instead of playing them, and its startup files are only written into the bench's temporary folders: your real settings are never touched.

The brain (`pacha_core::brain`) is driven from outside: `Brain::start` boots it on a `Host` and the time, `stop` ends it, `probe` reports its state (alive, errors, last error, safe mode, health, alarms, watches), `handle` takes one `Input` at a time (a change of a watched folder, a timer, a window action, a gesture, the pointer, the games, carrying), `poll_output` gives back what the window and the system must do (`Output`), and `next_deadline` says when to call it again. It has no clock and no thread: the caller passes the time with every input.

Coming from 0.9, a user can notice that:

- Petting the cat no longer hides a permission card. In 0.9 it marked the session as seen.
- “Seen”, “All seen”, `pacha seen`, and a permission bubble without a card that closes hand the question back to Claude Code at once. 0.9 kept the hook waiting, up to 590 s.
- After an answer, the next session's card shows on time even if the mouse stays where it clicked, and a permission bubble without a card no longer stays under the mouse when a card waits behind it. In 0.9 that card waited until the mouse moved, up to 590 s.
- On a card, a click on “Seen” begun in the first half second is ignored. 0.9 took it.
- A game started while the cat lands begins when the landing ends. In 0.9 the ball of yarn froze, and the laser ran during the landing then stopped.

In the files and logs:

- Times written to disk are whole milliseconds (see [the switch](#the-switch-0100), point 2).
- A key shaped like an index (`"0"`, `"12"`) in a file read back and rewritten (`prefs.json`, `names.json`) keeps its place, where 0.9 sorted it first. Real session ids are UUIDs with dashes.
- A lone half of a surrogate pair (`\ud800`) in a file read back and rewritten, or made by cutting `lastError` at 300 units (`health.json`), is written as U+FFFD, where 0.9 wrote it escaped.
- The depth of JSON has a fixed bound (see [the switch](#the-switch-0100), point 3).

### What the brain's caller does

The window and the system are the caller's: `pacha-desk` implements `Host` and runs the loop, the loop reads `Output` and hands the window its `Call`s. What the types make impossible, and who translates it:

| Case in the JavaScript core of 0.9 | Rust | Who | Test |
| :-- | :-- | :-- | :-- |
| `decide` with a value that is neither `allow` nor `deny` | `Action::Decide { request_id, value }` | the brain | `a_decision_with_an_unknown_value_only_moves_the_engine_on` |
| an unknown action, `action(null)` | impossible | the window: `Outcome.actions` is a `Vec<Action>` | the window's rename tests compare `Action`s |
| mistyped values (`quiet`, `sound`, `discreet`, `coat`, `pattern`, `closeMs`, `home`, `rename`, `volume`) | impossible | the window builds each `Action` from its own types | `the_game_field_reaches_the_brain_typed`, the rename tests |
| an unknown gesture | impossible | the window: two calls, `Gesture::Pet` and `Gesture::Hover` | the compiler refuses the case; `a_pet_purrs_out_loud` bounds the petting |
| `bubbleClosed` with a negative id | `Option<u64>` | the window keeps the brain's id as a `u64` | `a_closed_bubble_is_named_by_its_brain_id` |
| a pointer coordinate that is not finite | `x` absent, `y` 0, as JSON would | the brain | `a_pointer_coordinate_that_is_not_finite_reads_like_json` |
| `setupStatus` outside the four values | `Wiring` | the desk, through `setup::wiring` | `the_desk_reads_the_wiring_of_the_settings_it_is_given` |
| `processInfo` giving anything but an object | `Option<ProcStat>` | the desk | `a_process_state_is_read`, `a_process_state_can_also_be_asked_from_ps` |
| `Settings::read` giving `None`, a restore into an engine in use, a registry file name above 2^53 | `unreadable cat data files`; a new engine, at `start` only; `u64` | the conductor | the chantier 4 tests, unchanged |
| a request id outside `[a-z0-9-]{1,64}` | refused | the desk, through `request::write_reply`; the conductor counts the error | `replies_are_written_where_the_hook_waits_and_bad_ids_are_refused` |
| `watch.cancel`, `view.destroy` or `platform.stopped` throwing | `unwatch` without an error; `Destroy` and `Stopped` are outputs | the desk | `unwatching_twice_is_harmless` |
| a view without `applyPrefs`, a minimal platform | not applicable | none | none |
| a bounded read | cuts in the host's unit | the desk: bytes, then `from_utf8_lossy` | `files_are_read_written_and_listed` (cuts in the middle of an `é`) |
| `has_setup` | `true` | the desk | `the_real_desk_hooks_up_through_setup` |

Also the caller's:

- The timers: once `next_deadline()` has come, call `handle(Input::Timer, now)` while `next_deadline() <= now`, at most 50 rounds, as `cat.rs` does. Each call rings only the alarms that were due when it started (chantier 4 plan, "Minuteries").
- The changes: one change per `Input::Changed`, in the order they arrived, as `cat::pump` sends each change on its own. The order of the continuations relies on it.
- The time: `now` is the wall clock, in whole milliseconds since the epoch. It is written into `state.json`, `names.json` and `health.json`, and `next_deadline` is on the same timeline.
- A `Host::watch` that fails returns `cannot watch <folder>`, the message of 0.9 (`watch.rs` adds its reason after a colon; `Memory` says `simulated failure: watch <folder>`).
- `read_bounded` and `read_tail` cut in the host's unit (`Memory` in UTF-16 units, the real desk in bytes, then `from_utf8_lossy`), and `has_setup` is `true` for the real desk.

## The switch (0.10.0)

0.10.0 ships the Rust brain: `pacha-desk` hosts it, the window talks to it in types, and the program no longer embeds QuickJS. The product follows what QuickJS and `host.js` did, except in these places:

1. **`view: create` and `view: applySettings`** in the trace carry only `height`, `marginRight` and `marginBottom`, no longer the whole merged settings map. The window reads no more, and the Shell scenarios read nothing there.
2. **Times written to disk are whole milliseconds** (`state.json`, `seenAt` in `names.json`, `health.json`, the marker); the JavaScript desk gave fractional ones. 0.9 files are read back (`files_left_by_0_9_2_are_read`): a fractional `seenAt` is kept as it is (`f64`), a fractional time in `state.json` is floored (`Millis::from_f64`). Going back to 0.9 works too: 0.9.2 reads a whole-number time like any number. `crates/pacha-core/tests/data/read-by-0.9/` holds `state.json`, `names.json` and `prefs.json` as a stopped brain left them and 0.9 read them back, and `a_stopped_brain_leaves_the_bytes_0_9_reads` (`crates/pacha-core/tests/spec/conductor/downgrade.rs`) compares the brain's files with them byte for byte: when it fails, what 0.9 would read has changed, so check a return to 0.9 by hand before freezing new bytes.
3. **The depth of JSON has a fixed bound,** `JSON_DEPTH` = 600, where QuickJS's depended on its stack. Past it, the file counts as broken in both cases (between 601 and 4,581 levels, 0.9.2 read a file whole and 0.10.0 counts it as broken: an event is salvaged as partial, and a request is filed without `pacha_request`, so it gets no card, only the plain permission bubble with no tool, no command and no buttons). `JSON.parse` in QuickJS reads up to 4,581 levels under the brain's limits (48 MiB, 512 KiB stack); the Rust bound is 600. The rule: the largest hundred, at most 4,500, for which every depth test passes with its thread temporarily set to 320 KiB, then never below 128. 320 KiB is 5/8 of 512 KiB, which leaves room for the 32 bytes of shadow space the Windows x64 calling convention reserves per call and for its stack probes; the committed tests run in a 512 KiB thread, half of Windows' 1 MiB main thread. Three tests prove the bound, the third running a whole brain fed settings, prefs, names, state, a personal language file, the Claude Code status file, a registry entry, a deep `AskUserQuestion` and a deep non-Bash `PermissionRequest`, each at the bound, plus a live settings reload. The hook reads requests with the same bound (`request::read_payload`): 0.9.2 filed a request deeper than 128 levels without its `pacha_request`, so it got no card, only the plain permission bubble. It now gets a card that can answer, up to `JSON_DEPTH`.
4. **`list` no longer returns the size,** which the conductor never read.
5. **`ppid` is read on 32 bits.** A Linux pid fits in 22 bits, macOS's and Windows' in 32.
6. **The wake-up is counted in whole milliseconds** from wall-clock deadlines, instead of monotonic alarms with a fractional delay. The brain already rounds the director's deadline up (chantier 4): the wake-up is never early.

Departures from the spec that stay until chantier 7:

- `unsafe` in `pacha_desk::clock`, to be sorted at chantier 7 into one platform module per system (§7.1, point 6).
- `sound.rs` stayed in `pacha-puppet`.
- The three embedded languages are embedded twice, by `pacha-puppet` and by `pacha-desk`.
- `Call` and `Output::into_call` carry a `Value` from the core out to the window.
- The window's settings bounds exist twice, in `WindowSettings::read` in the core and in `Look::from` in the window. `the_core_window_settings_agree_with_the_window_look`, in the window, ties the two copies (an empty, an out-of-bounds and a mistyped map give the same `Look` through both) until the window reads typed settings at chantier 7.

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

The lints are set once for the workspace, in `Cargo.toml`: clippy's `pedantic` group, no `unwrap`, `expect`, `panic` or indexing outside the tests, and `unsafe` refused. Where the code does not follow them yet, an `#[expect(…, reason = "…")]` says why; it turns into an error the day it is no longer needed.

- The whole of `pacha-puppet` and of `pacha`: indexing, and `expect` in `pacha-puppet`, written before the lints and gone when that code is reshaped; casts between integers and floats, the pixel geometry being in `f32`. `pacha-desk` joins them for indexing: `request.rs` and `setup.rs`, moved from `pacha-puppet` unchanged, each start with an `#![expect]` in place of the crate-wide one.
- Each of the 15 `unsafe` uses (fonts mapped into memory, leaving the terminal, the local time zone through the C library, Windows and macOS calls), on its own function or impl, with a `// SAFETY:` line that says why it holds.
- Single functions, each with its reason: the longest ones of the window, its structures with many switches, the hookup's `install`.
- Tests and examples: `unwrap`, `expect` and `panic`, since a failed step fails the test.

The dependencies (`deny.toml`): known vulnerabilities and yanked versions refused, permissive licences only (the fonts egui bundles add the OFL and the Ubuntu font licence, for that crate alone), crates.io as the only source.
