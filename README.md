<div align="center">

<img src="docs/readme/rest.gif" width="300" alt="The cat sitting, blinking and swishing its tail">

# Pacha

**A cat on your desktop that speaks for your Claude Code sessions.**

It tells you which session is waiting for your permission, which one has finished, and where your quota and context stand.<br>
You can pet it, play laser with it, let it play with a ball of yarn, and pick it up to drop it somewhere else, even on another screen.

`Linux` · `Rust` · `.deb package` · `English, French, Japanese` · `v1.1.1`

</div>

---

## At a glance

<table>
<tr>
<td align="center" width="33%"><img src="docs/readme/call.gif" width="250" alt="Paw raised, it calls you"><br><b>It calls you</b><br><sub>A session is waiting for your permission: paw raised, a meow, a bubble.</sub></td>
<td align="center" width="33%"><img src="docs/readme/joy.gif" width="250" alt="It jumps for joy"><br><b>It cheers</b><br><sub>A session has finished its turn: it hops, with a “mrrp”.</sub></td>
<td align="center" width="33%"><img src="docs/readme/sleep.gif" width="250" alt="It falls asleep as a loaf"><br><b>It sleeps</b><br><sub>Nothing is running: curled up as a loaf, it breathes.</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/readme/laser.gif" width="250" alt="It chases the red dot"><br><b>It plays laser</b><br><sub>Middle click: it runs, crouches and pounces, across all your screens.</sub></td>
<td align="center"><img src="docs/readme/yarn.gif" width="250" alt="It swats a ball of yarn, then sits up to juggle it with both paws"><br><b>It plays with yarn</b><br><sub>The “Yarn” tile in its board, or <code>pacha yarn</code>: it chases it, swats it, juggles it, while you work.</sub></td>
<td align="center"><img src="docs/readme/carried.gif" width="250" alt="Picked up by the scruff, it dangles, then lands"><br><b>Pick it up</b><br><sub>Click and hold: it dangles by the scruff, let go, it lands on its feet.</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/readme/purr.gif" width="250" alt="A hand strokes its head, it closes its eyes and purrs"><br><b>It purrs</b><br><sub>Rub it with the mouse, or scroll on it: eyes closed, a purr.</sub></td>
<td align="center" colspan="2"><img src="docs/readme/coats.png" width="250" alt="The 36 coats and patterns"><br><b>Your way</b><br><sub>6 coats × 6 patterns, switched on the fly.</sub></td>
</tr>
</table>

<sub>Animations rendered from the cat's drawing (`tools/draw.py gifs`). Personal use: Pacha is drawn after a meme that belongs to its author.</sub>

## Install

On Ubuntu 22.04 or later, or Debian 12 or later (amd64), a package, like any other application, from Pacha's own apt repository:

```bash
sudo wget -O /etc/apt/sources.list.d/pacha.sources https://jonasjallet.github.io/pacha/pacha.sources
sudo apt update
sudo apt install pacha
```

That's it. New versions then come with the updates of your system. Pacha is in your applications menu, and it starts with your session. The package, the command and the folders are all called `pacha`.

- **Connect** adds the cat to Claude Code's hooks and status line (`~/.claude/settings.json`). The file is backed up first, the order of your keys is kept, and nothing is written if the file has an unexpected shape: the bubble then tells you why. **Later** never asks again, the button stays in Settings until it is done, then a green pill reads “Connected to Claude Code”.
- **Starting with the session** is set up for everyone by the package (`/etc/xdg/autostart`). The switch in Settings turns it off for you alone (a `~/.config/autostart/pacha.desktop` that masks it), turning it on again restores the default.
- **Without the repository**, download the package from the [latest release](https://github.com/JonasJallet/pacha/releases/latest) and give it to `sudo apt install ./` followed by its name. You then watch for new versions yourself. The three commands above can be run later, over it.
- **After an update**, restart the cat: `pacha stop && pacha start`. Until then, the old cat stays on the screen, with its old card.
- **Uninstall**, in this order: `pacha uninstall`, which removes the cat from Claude Code's settings and restores your original status line, `pacha stop`, which takes it off the screen, then `sudo apt remove pacha`, which also takes the start at login away, and `sudo rm /etc/apt/sources.list.d/pacha.sources`, which forgets the repository. With the package removed first, Claude Code would keep calling a program that is gone, and your status line would stay empty. Your settings from before the connection are also kept next to them: `~/.claude/settings.json.before-pacha-*`. If you install Pacha again later, start it once from its icon in the applications menu, then connect it in Settings: its bubble does not ask a second time.

The package installs the program (`/usr/bin/pacha`), its menu entry, its icon (the cat's head), the autostart entry, its licence, the sound credits and the licences of everything built into the program (`/usr/share/doc/pacha/copyright`). No script runs at install time: nothing is written to home folders. About 4 MB, 10 MB once installed.

To build it yourself, from this repository, you need [Rust](https://rustup.rs), then `sudo apt install build-essential python3-pil gjs gir1.2-gdkpixbuf-2.0 librsvg2-common`. `tools/package-deb.sh` makes `dist/pacha_<version>_amd64.deb`, which installs on a system as recent as yours, or newer.

## What it shows

| You see | It means |
| :-- | :-- |
| Curled up as a loaf, eyes closed, breathing | Nothing is running. |
| Sitting, awake: it blinks, swishes its tail | A session is working. A turn that ends while its agents still run in the background is not finished: the board says how many. |
| Alert, a red badge next to it | A session is waiting for you (the number: how many). Clicking it opens the board. |
| Paw raised, meowing, a bubble | It is telling you. It insists, then fidgets, if it lasts. |
| It hops, laughing eyes, blue badge | A session has finished its turn. |
| Ears down | A session stopped on an error, or the cat itself can no longer see anything. |
| Laughing eyes, purring | You are petting it. |
| Standing, it runs, crouches, pounces | You are playing laser. |
| It chases a ball of yarn, swats it, juggles it with both paws, or nibbles it lying flat | It is playing with yarn. |
| Curled up against its ball of yarn | It played with yarn and fell asleep. This one does not mean that nothing is running: the badge and the bubbles still tell. |
| Hanging by the scruff, legs dangling | You are carrying it. |

It does not lie back down as soon as the work stops: it waits for twenty quiet seconds (`dozeMs`).

Bubbles cover: permission, question, stop on error, end of turn, quota, context (with the `/compact` tip at 95 %), suspended session, forgotten sessions. Each one is said only once: no reminders, the badge counts what is still waiting. When you come back after being away, there is no summary: each session still waiting gets its bubble, once. One bubble at a time, a permission goes ahead of the rest. They stay for the chosen time (“Auto close”, 10 s by default).

**You can answer from the bubble.** “Allow” or “Deny” answers a permission. “Deny” stops Claude, which waits for your instructions. When Claude asks one question and you pick one of two or three answers, the bubble shows them, with what each one means. If one is too long for a button, you only read them there, and answer where the session runs. That is also where you approve a plan.

**What the card shows.** The command, or the file and its change, then every other field, even an empty one (only a few options that are off are left out), and the folder a command runs in. A request to leave Claude Code's sandbox comes first, in red. A Bash command, and the text written in a file or a cell, have a light background: every line on it is part of them, even one that looks like a description. The card of another tool has no light background: read all of it. The card scrolls, “Show all” makes it taller, and a line says so when the request is cut.

**What could mislead you.** A character that cannot be seen is written as its code (`‹U+202E›`). In a command or a path, a sign that looks like another one is shown as its code, or between marks (`‹’›`). So is a letter that looks Latin but is not, among Latin ones.

**How long it stays.** Until you answer or click “Seen”, about ten minutes at most. Requests of several sessions come one after the other. In one session, the last one takes the card, and the one before is asked where the session runs. The bubble of your answer says so, and the badge keeps counting that session until it works again or you click “Seen”. You can also answer where the session runs: the first answer wins, and the bubble goes away. “Seen” hands the question back to Claude Code, which asks it there. If the cat finds that your answer did not reach Claude, the bubble says so: answer where the session runs.

**No click by accident.** A click begun in the half second after answer buttons show, or show again, is ignored, on “Seen” too. “Connect”, “Update” and “Later” wait as well. The keyboard never answers.

Connected before version 0.7.0? The cat offers to update the connection at each start.

**Sessions carry the title Claude Code gives them** (“Merge the two migrations”), read from the end of the session's log. Without a title yet, the name of their folder, with a number if two sessions share the folder. In discreet mode, the folder only.

## Gestures and commands

| Gesture | Command | Effect |
| :-- | :-- | :-- |
| Click on the cat | | The board: sessions, their state, since when, the quota, “All seen” at the top next to the cross (when a session is waiting to be seen), three tiles “Laser”, “Yarn” and “Its corner” (greyed when it is already there), and at the bottom two round buttons, settings and quit (their name shows on hover). |
| The pencil that shows when hovering a session in the board | | Gives the session a nickname, in Pacha only: Enter keeps it, Escape cancels, an empty name gives back the one from Claude Code. Shown in the board and the bubbles (not in discreet mode), kept in `~/.local/state/pacha/names.json` and forgotten 30 days after the session ends. |
| **Click and hold on the cat** (0.3 s), or press then drag | | **It is picked up**: it dangles by the scruff under a closed hand. Carry it wherever you like, on any screen, let go, it falls to the floor, lands crouched, then sits. Its spot is remembered, screen included. |
| Rub the cat with the mouse, or scroll on it | `pacha pet` | It purrs. |
| Middle click, or the “Laser” tile | `pacha play` | A red dot follows the mouse, on every screen. Its eyes follow the dot. The cat runs along the floor, crouches and pounces (one time in three, higher). A higher dot makes it jump. Higher still, near an outer edge, it tries to climb, holds on for a moment, then slides down. From one screen to the next, it jumps the step when the floors are not at the same height. A click ends the game, it ends on its own after 30 s without movement or 2 min of play. It stays where the game took it. |
| The “Yarn” tile | `pacha yarn` | It plays on its own with a ball of yarn at the bottom of your screens: it runs after it, crouches and pounces, swats it, sits up to juggle it between its two front paws, lies flat to nibble it, and now and then sits to watch it. Your desktop stays usable: only the cat takes clicks, the ball lets them through. A click on the cat ends the game, holding it picks it up. A bubble ends the game, and while a bubble is waiting the game does not start (the tile is greyed, `pacha yarn` says why). Quiet mode does not end it. After about 3 minutes it falls asleep against its ball, until you click it (`yarnAwakeMs`). It stays where the game took it. |
| “Allow” / “Deny”, or an answer, in a bubble | | Answers Claude Code from the bubble (see above). |
| “Seen” at the top right of a bubble or next to a session in the board, “All seen” at the top of the board | `pacha seen` (all) | The session leaves the badge. A question the cat was holding for it goes back to Claude Code, unanswered. |
| The cross in the top right corner | | Closes a bubble without “Seen”, the board or the settings page. The round ‹ at the top left of the settings page goes back to the board. |
| The “Its corner” tile in the board | `pacha home` | Sends it back to its corner, bottom right of the main screen. |
| | `pacha quiet on` / `off` | No more bubbles, the badge keeps counting. |
| “Discreet mode” in the settings | `pacha discreet on` / `off` | No words coming from a session are shown: a permission's command stays hidden until “Show”, and “Allow” waits for it. |
| | `pacha status` | Whether it is running, whether it is connected to Claude Code, what it sees. If the folder where the events arrive is refused, it names the folder at fault and says why. |
| | `pacha test` | A fake event: the cat should answer with a bubble. |
| | `pacha stop` / `start` | Stops it (and keeps it from restarting at login), starts it again, like its icon in the applications menu. If the cat does not start, `pacha start` says so, with the reason when it knows it. |

Over the cat and its badge, the pointer becomes a hand: they are clickable. The cat takes the keyboard only when you rename a session; its board then keeps it, ignoring every key, until you click another window or the board closes. It steps back behind a fullscreen window. The empty space around it lets clicks through. During a laser game or while carried, its window covers the usable area of all screens (not the system bars): there, the mouse is the red dot, or the hand carrying it. During a yarn game, its window keeps its size and follows it, and the ball has its own small window that lets clicks through.

### Several screens

On Linux, the cat's floor is the bottom of all your screens side by side, without the dock and the top bar.

- It settles where you left it, on the screen remembered by its name (`DP-1`, `eDP-1`…).
- A screen unplugged or turned off (the laptop without its screens): it settles right away in its corner of the main screen, and goes back to its spot when the screen returns.
- Screens stacked one above the other: only the lowest one counts.

On Windows and macOS, it stays on the main screen. There, the cat's whole window takes the clicks (a rectangle a little larger than the cat): during a yarn game, a click right beside the cat ends it.

## Settings

In the cat: the round settings button at the bottom of the board. Each choice applies immediately and is kept in `~/.config/pacha/prefs.json`.

- At the top, the cat's behaviour, one line each with a switch:
  - **Launch at login**: the switch shows what the system will actually do.
  - **Discreet mode**: bubbles keep commands and messages to themselves.
  - **Sounds** and their **Volume** (see below).
  - **Auto close** (10 s by default): a “‹ 10 s ›” selector, 5 s to 3 min, or Never. Bubbles (except those with a card), board and settings page close on their own, while the mouse is over them, the countdown pauses. A permission bubble without answer buttons stops pausing once another session's request waits behind it.
- **Connect to Claude Code**: until it is done, “Update” when the connection predates answering from the bubble, then the green pill, with Claude Code's little character (drawn after its terminal logo, an Anthropic trademark, for personal use).
- **Coat**: taupe (the original cat), black, blue grey, ginger, cream, chocolate. **Pattern**: patches, solid, tabby, Siamese, tuxedo, calico.
- **Sounds** (on, volume 50 % by default):

  | Moment | Sound |
  | :-- | :-- |
  | A session is waiting for you (permission, question) | a meow, longer when it insists, double when it shouts |
  | A session stops on an error | a plaintive meow |
  | End of turn, or `pacha test` | a “mrrp” |
  | Petting | a purr, breath after breath, as long as it lasts |

  At most one meow every five seconds. In silence mode (`pacha quiet on`), no more meows (the purr stays: it answers your hand).
- **Language**: three round flags (French, English, Japanese, their name on hover), English by default. `PACHA_LANGUAGE=fr` (or `en`, `ja`, `auto`: the system's) in the environment changes the starting language, as long as nothing has been chosen in the page. Bubbles, board and page switch right away, a bubble already shown stays as it was said. Japanese is drawn with a system font (Noto Sans CJK on Ubuntu, Yu Gothic or Meiryo on Windows, Hiragino on macOS).
- At the bottom of the page, discreetly, the program's version.

Through files reloaded on the fly:

- `~/.config/pacha/settings.json`, on top of `data/settings.json`: `{"height": 160}` (height of the sitting cat, 130 points by default), `{"marginRight": 120}`, `{"marginBottom": 48}`, `{"life": "calm"}` (rarer idle movements) or `{"life": "frozen"}` (none), `{"dozeMs": 60000}`, `{"yarnAwakeMs": 300000}` (how long it plays with yarn before its nap), `{"tone": "sober"}` (plain bubbles instead of polite ones).
- `~/.config/pacha/language-<code>.json` (`fr`, `en`, `ja`), on top of `data/languages/<code>.json`: the bubbles' phrases and their formats (durations, quotes). Same shape as the shipped file, a missing key keeps its shipped phrase. The window's labels (`ui`) cannot be changed there.

## With Claude Code

The cat sees sessions in three ways:

```
Claude Code ── event ───────▶ hook ─────────────────▶ …/pacha/events/   ┐
Claude Code ── status line ─▶ wrapper ──────────────▶ …/pacha/status/   ├─▶ pacha-desk reads ─▶ pacha-core decides ─▶ the cat
Claude Code ── registry ────▶ ~/.claude/sessions/                        ┘
```

- **Without connecting**, the registry is enough to know who is working and who is waiting.
- **Connected**, it gets the details: the requested command, the last sentence, ends of turn, errors. With the status line, it also gets the quota and the context. Sessions already open reload their settings on their own.
- **The Claude Code extension for VS Code** (and JetBrains) and **the Code tab of the desktop app** read the same settings: their sessions notify the cat like terminal ones. The documentation does not say whether they run the status line: quota and context may only come from the terminal.
- claude.ai conversations leave no trace on the machine: the cat cannot see them.

What the cat never does by itself: block or slow down a session, answer or approve for you, close anything in Claude Code, spin in a loop while idle.

## Going further

- How the program is cut, and the way an event takes to the cat: [ARCHITECTURE.md](ARCHITECTURE.md).
- Building Pacha, its rules, its sounds, what it costs, its limits, its tests and its checks: [DEVELOPMENT.md](DEVELOPMENT.md).

## Licence

The code is under the [MIT licence](LICENSE), © 2026 Jonas Jallet. The cat is drawn after a meme that belongs to its author: its look is not covered by this licence.
