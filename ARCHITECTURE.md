# Pacha: architecture

How the program is cut, and the way an event takes through it. Building, tests and limits are in [DEVELOPMENT.md](DEVELOPMENT.md).

## Four crates

```
              pacha             the program: commands, hook, window
             /  |  \
            /   |   \
  pacha-desk    |    pacha-puppet
  the system    |    the drawing
            \   |
             \  |
           pacha-core
           the decisions
```

A crate depends only on those below it. `pacha-puppet` depends on no other crate of the workspace.

- **`crates/pacha-core/`** decides everything: sessions, bubbles, quota, the cat's moves, the games, the settings. It reads neither the clock, nor a file, nor the environment: the time comes with each call, the rest through the `Host` trait (`host.rs`). Its `clippy.toml` refuses those calls. The languages (`languages.rs`) are embedded when it is compiled.
- **`crates/pacha-desk/`** is the system. `Desk` (`desk.rs`) implements `Host`: files, folders, watches, processes, the time zone. `ensure_private_folder` makes the folders of the exchange. On Linux and macOS, it closes them to others, and refuses a link, a folder of someone else, or one placed where anyone can change it. `Cat` (`cat.rs`) runs the brain and gives it the time. It also holds the connection to Claude Code (`setup/`), the requests and their answers (`request.rs`) and the sounds (`sound.rs`). It draws nothing.
- **`crates/pacha-puppet/`** draws: the cat (`cat/`: what it does, how it passes from one act to the next, its body, its painting), the coats (`coat.rs`), the flags (`flags.rs`), the ball and the icons (`paint.rs`). It knows nothing of sessions or windows.
- **`crates/pacha/`** is the program: the commands (`cli.rs`), the start and what prevents it (`start.rs`), the hook (`hook.rs`), the status line (`statusline.rs`) and the window (`stage/`). The window decides nothing about the sessions: it shows what the brain says and reports what the user does. It keeps its own screen matters: how the cat falls, when the board closes by itself, the half second before a card, or the offer to connect, takes a press.

Inside the core: `brain` is the way in, `conductor` starts, rereads the disk and counts failures, `engine` holds the sessions and the bubbles, `director` moves the cat, `reader` reads what Claude Code leaves, `card` writes what a permission asks for (`card/mod.rs`) and what a question offers (`card/questions.rs`), and tells what is run or opened from what is read (`card/run.rs`), `text` marks a character that cannot be seen or could pass for another one, `basics` keeps the rules of 0.9 for numbers, text and JSON, `memory` is a `Host` in memory for the tests.

The same word can name two things, and the module says which: `Action` (brain, engine), `Pose` (engine, director), `Entry` (`host.rs`, engine), `Later` (conductor, director), `Stage` (brain, window).

## From an event to the screen

1. Claude Code runs `pacha hook`. `hook.rs` writes the event as a file in `events/`, in the runtime folder ([below](#what-stays-on-disk)).
2. `watch.rs` sees the file and wakes the window: `Stage::step` calls `Cat::pump`.
3. `pump` gives the brain one `Input::Changed` per change, then `Input::Timer` as long as a deadline is due.
4. `Brain::handle` hands the change to the conductor. It reads the file through `Host`, `reader` turns it into a typed event, then the file is removed and the engine gets the event.
5. The engine decides, the director follows with the cat's moves. The result waits as `Output`s: views (a bubble, the board's content, the settings) and commands for the cat.
6. `Stage::step` applies them, the views first, and the window draws.

The way back: a click becomes an `Action`, `Cat::action` passes it to the brain, and an answer to a permission leaves through `Host::reply` as `requests/<id>.json`, where the waiting hook reads it. The conductor first asks `Host::process_info` whether that hook is still there, before the card as before the answer: an answer that nobody waits for is told as lost.

Where a text becomes safe to show: the core passes what comes from a session once through a rule of `text`, where it comes in, for the lines of a card, every bubble and the board ([the rules](DEVELOPMENT.md#answering-from-the-bubble)). `text.rs` knows what cannot be seen. In `text/`, `alike.rs` applies the rules, `signs.rs` and `letters.rs` hold the lists, `address.rs` finds the host of an address, and `twins.rs` compares the two halves of an edit. The window then replaces, on a card only, what its fonts do not draw (`stage/letters.rs`).

## One frame of the window

`Stage::step` runs first: the brain (`Cat::pump`), then every view, then every command, then the voice and the time of the next wake-up. Then `frame_ui` draws: the window's place, the games, the outline that takes clicks, the pointer and the panel, the cat, its badge, the laser's dot. When nothing moves, the window sleeps until the mouse, a change on disk, the brain's next deadline or one of its own timers wakes it.

| `crates/pacha/src/stage/` | What it does |
| :-- | :-- |
| `mod.rs` | `Stage`: its state, the frame, the views |
| `launch.rs` | opens the window |
| `input.rs` | pointer, clicks, petting, picking up |
| `commands.rs` | carries out the director's commands |
| `actor.rs` | plays the director's commands on the cat, its strolls, its place on the floor |
| `cat.rs` | draws the cat and its badge, no more often than they change |
| `motion.rs` | falling, the wall, carrying |
| `games.rs` | the laser and the ball of yarn on screen |
| `panel.rs` | the second window: a bubble, the board or the settings |
| `bubble.rs`, `board.rs`, `settings.rs` | what the panel shows |
| `card.rs` | the card of a request inside its bubble: its rows, its grounds, its scrolling |
| `letters.rs` | on a card, the code of a character that no font draws, or of an accent that leaves no trace |
| `widgets.rs` | balloon, buttons |
| `theme.rs` | the light and dark colours, and the system's choice |
| `prefs.rs` | the preferences the window uses |
| `place.rs` | screens, and where the window goes |
| `outline.rs` | on Linux, the outline that takes clicks, the ball kept in front of the cat |
| `tempo.rs` | the steady beat of the pictures |
| `window.rs` | size, hiding during a resize |

## `unsafe`

The workspace refuses it. The exceptions are the system modules, `platform/unix.rs` and `platform/windows.rs` in `pacha` and `pacha-desk`, `platform/macos.rs` in `pacha`. They give the rest of the code safe functions, and each use has a `// SAFETY:` line. `pacha-core` and `pacha-puppet` forbid it.

## Errors

`DeskError`, `PuppetError` and the program's `Failure` are types, each in the `error.rs` of its crate. An error becomes text in two places:

- the program, when it shows it: a command, the trace, the note under “Launch at login”,
- the desk, when it answers the brain: a `HostError` is a message. The brain counts them and keeps the last one in `health.json`, where `pacha status` reads it. When connecting to Claude Code fails, the bubble says why. What goes wrong while watching the folders, the desk writes in its own log, on the error output.

At the 5th error the cat says that it is not feeling well, at the 25th it stops. `every_message_of_the_desk_is_kept`, `every_message_of_the_drawings_is_kept` and `every_message_of_the_program_is_kept` hold the messages.

## What stays on disk

| Folder (Linux) | Content |
| :-- | :-- |
| runtime: `$XDG_RUNTIME_DIR/pacha`, else `~/.cache/pacha` | `events/`, `status/`, `requests/`, `state.json`, `health.json`, `overflow` |
| settings: `$XDG_CONFIG_HOME/pacha`, else `~/.config/pacha` | `prefs.json`, `settings.json`, `language-<code>.json`, `stop`, `claude-dir`, `statusline-original` |
| state: `$XDG_STATE_HOME/pacha`, else `~/.local/state/pacha` | `names.json`, `pacha.lock`, `starting`, `sounds/` |

Nothing of a permission request stays once it is read: `state.json` is written without it, `health.json` without the details of the sessions. An answer left in `requests/` is removed at the next start, with the old temporary files and `health.json`.

Two sets of frozen files hold what must not move:

- `crates/pacha-core/tests/data/read-by-0.9/`: `state.json`, `names.json` and `prefs.json` as 0.9 read them. `a_stopped_brain_leaves_the_bytes_0_9_reads` compares what the brain writes with them, byte for byte.
- `tests/fixtures/`: events as Claude Code sent them, read by the tests of `reader`.
