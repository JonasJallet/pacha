# Pacha: user guide

Everything the cat does, in detail. To discover it or to install it, start with the [README](README.md).

- [Installing, updating, removing](#installing-updating-removing)
- [What the cat shows](#what-the-cat-shows)
- [Bubbles](#bubbles)
- [Answering from the bubble](#answering-from-the-bubble)
- [The board](#the-board)
- [Playing with it](#playing-with-it)
- [Commands](#commands)
- [Settings](#settings)
- [Several screens](#several-screens)
- [How it sees your sessions](#how-it-sees-your-sessions)

## Installing, updating, removing

The three commands of the [README](README.md#install) add Pacha's apt repository and install the package. The package, the command and the folders are all called `pacha`.

### Connecting it to Claude Code

At its first start, the cat offers to connect.

- **Connect** adds it to Claude Code's hooks and status line, in `~/.claude/settings.json`. The file is backed up first and the order of your keys is kept. If the file has an unexpected shape, nothing is written and the bubble tells you why.
- **Later** never asks again. The button stays in Settings until it is done, then a green pill reads “Connected to Claude Code”.

If you connected it before version 0.7.0, the cat offers to update the connection at each start.

### Starting with your session

The package sets it up for everyone (`/etc/xdg/autostart`). The switch in Settings turns it off for you alone, with a `~/.config/autostart/pacha.desktop` that masks it. Turning it on again restores the default.

### Updating

New versions come with the updates of your system. After one, restart the cat:

```bash
pacha stop && pacha start
```

Until then, the old cat stays on the screen, with its old card.

### Without the repository

Download the package from the [latest release](https://github.com/JonasJallet/pacha/releases/latest) and give it to `sudo apt install ./` followed by its name. You then watch for new versions yourself. The three commands of the README can be run later, over it.

### Removing it

In this order:

```bash
pacha uninstall
pacha stop
sudo apt remove pacha
sudo rm /etc/apt/sources.list.d/pacha.sources
```

1. `pacha uninstall` removes the cat from Claude Code's settings and restores your original status line.
2. `pacha stop` takes it off the screen.
3. `apt remove` takes the program away, and the start at login with it.
4. The last line forgets the repository.

With the package removed first, Claude Code would keep calling a program that is gone, and your status line would stay empty. Your settings from before the connection are also kept next to them: `~/.claude/settings.json.before-pacha-*`.

If you install Pacha again later, start it once from the applications menu, then connect it in Settings: its bubble does not ask a second time.

### What the package holds

The program (`/usr/bin/pacha`), its menu entry, its icon, the autostart entry, its licence, the sound credits and the licences of everything built into the program (`/usr/share/doc/pacha/copyright`). No script runs at install time and nothing is written to home folders. About 4 MB, 10 MB once installed.

## What the cat shows

| You see | It means |
| :-- | :-- |
| Asleep, as a loaf, curled up or on its side | Nothing is running. |
| Awake and busy: it washes, looks around, listens, watches its tail or a fly, scratches, yawns, stretches, kneads, takes a few steps, stalks something only it can see | A session is working. The more of them, the livelier the cat. |
| Alert, a red badge next to it | A session is waiting for you. The number says how many, and a click on it opens the board. |
| It waves a paw, knocks on the glass, meows, with a bubble | It is telling you. It insists, if it lasts. |
| It hops for joy, a blue badge | A session has finished its turn. |
| Ears down | A session stopped on an error, or the cat itself can no longer see anything. |
| Eyes closed, purring, its head leaning into the pointer | You are petting it. |
| It runs, crouches, wiggles, pounces | You are playing laser. |
| It chases a ball of yarn, swats it, juggles it, or nibbles it lying flat | It is playing with yarn. |
| Curled up against its ball of yarn | It played and fell asleep. This one does not mean that nothing is running: the badge and the bubbles still tell. |
| Hanging by the scruff, legs dangling | You are carrying it. |

- A turn that ends while its agents still run in the background is not finished: the board says how many.
- The cat does not lie down as soon as the work stops: it waits for twenty quiet seconds.

## Bubbles

A bubble tells you about a permission, a question, a stop on an error, an end of turn, the quota, the context (with the `/compact` tip at 95 %), a suspended session or forgotten sessions.

- **One at a time**, and a permission goes ahead of the rest.
- **Said only once.** No reminders: the badge counts what is still waiting. When you come back after being away, there is no summary, each session still waiting gets its bubble, once.
- **They close on their own** after the time you choose (“Auto close”, 10 s by default).

Sessions carry the title Claude Code gives them (“Merge the two migrations”), read from the end of the session's log. Without a title yet, they carry the name of their folder, with a number if two sessions share it. In discreet mode, the folder only.

## Answering from the bubble

- **A permission**: “Allow” or “Deny”. “Deny” stops Claude, which waits for your instructions.
- **A question**: when Claude asks one question and you pick one of two or three answers, the bubble shows them, with what each one means. If one is too long for a button, you only read them there, and answer where the session runs.
- **A plan** is approved where the session runs.

You can always answer where the session runs instead: the first answer wins, and the bubble goes away. “Seen” hands the question back to Claude Code, which asks it there.

### What the card shows

- The command, or the file and its change, then every other field, even an empty one (only a few options that are off are left out), and the folder a command runs in.
- A request to leave Claude Code's sandbox comes first, in red.
- A Bash command, and the text written in a file or a cell, have a **tinted background**: every line on it is part of them, even one that looks like a description. The card of another tool has no tinted background: read all of it.
- The card scrolls, “Show all” makes it taller, and a line says so when the request is cut.

### What could mislead you

- A character that cannot be seen is written as its code (`‹U+202E›`).
- In a command or a path, a sign that looks like another one is shown as its code, or between marks (`‹’›`). So is a letter that looks Latin but is not, among Latin ones.

### How long it stays

Until you answer or click “Seen”, about ten minutes at most.

- Requests of several sessions come one after the other.
- In one session, the last request takes the card, and the one before is asked where the session runs. The bubble of your answer says so, and the badge keeps counting that session until it works again or you click “Seen”.
- If the cat finds that your answer did not reach Claude, the bubble says so: answer where the session runs.

### No click by accident

- A click begun in the half second after answer buttons show, or show again, is ignored, on “Seen” too. “Connect”, “Update” and “Later” wait as well.
- The keyboard never answers.

## The board

A click on the cat opens it. It shows your sessions, their state, since when, and the quota.

| Button | What it does |
| :-- | :-- |
| “Seen”, next to a session | The session leaves the badge. A question the cat was holding for it goes back to Claude Code, unanswered. |
| “All seen”, at the top | The same for all of them. It shows when a session is waiting to be seen. |
| The pencil, when hovering a session | Gives it a nickname, in Pacha only. Enter keeps it, Escape cancels, an empty name gives back the one from Claude Code. |
| “Laser”, “Yarn” | Start a game. |
| “Its corner” | Sends the cat back to its corner, bottom right of the main screen. Greyed when it is already there. |
| The two round buttons | Settings, and quit. Their name shows on hover. |
| The cross, top right | Closes the board, the settings page, or a bubble without “Seen”. |

Nicknames show in the board and in the bubbles (not in discreet mode). They are kept in `~/.local/state/pacha/names.json` and forgotten 30 days after the session ends.

The cat takes the keyboard only when you rename a session. Its board then keeps it, ignoring every key, until you click another window or the board closes.

## Playing with it

### Picking it up

Click and hold it for 0.3 s, or press then drag. It dangles by the scruff under the closed hand of the pointer. Carry it wherever you like, on any screen, and let go: it falls to the floor, lands crouched, then sits. Its spot is remembered, screen included.

### Petting

Rub it with the mouse, or scroll on it.

### Laser

Middle click on the cat, or the “Laser” tile. A red dot follows the mouse, on every screen.

- The cat follows it with its eyes, runs along the floor, crouches and pounces (one time in three, higher).
- A higher dot makes it jump. Higher still, near an outer edge, it tries to climb, holds on for a moment, then slides down.
- From one screen to the next, it jumps the step when the floors are not at the same height.
- A click ends the game. It also ends on its own after 30 s without movement or 2 min of play. The cat stays where the game took it.

### Yarn

The “Yarn” tile. The cat plays on its own with a ball at the bottom of your screens, while you work.

- It runs after it, crouches and pounces, swats it, sits up to juggle it between its two front paws, lies flat to nibble it, and now and then sits to watch it.
- Your desktop stays usable: only the cat takes clicks, the ball lets them through.
- A click on the cat ends the game, holding it picks it up. The cat stays where the game took it.
- A bubble ends the game, and while a bubble is waiting the game does not start: the tile is greyed, and `pacha yarn` says why. Quiet mode does not end it.
- After about 3 minutes it falls asleep against its ball, until you click it.

### Its window

- Over the cat and its badge, the pointer becomes a hand: they are clickable. The empty space around it lets clicks through.
- On Linux, it stays in front of a fullscreen window, a video for example, and so do its bubbles. A click on them leaves the keyboard to that window. The lock screen and the overview hide it.
- During a laser game or while carried, its window covers the usable area of all screens (not the system bars): there, the mouse is the red dot, or the hand carrying it.

## Commands

| Command | What it does |
| :-- | :-- |
| `pacha start` / `stop` | Starts it, like its icon in the applications menu. Stops it, and keeps it from restarting at login. If the cat does not start, `pacha start` says so, with the reason when it knows it. |
| `pacha status` | Whether it is running, whether it is connected to Claude Code, what it sees. If the folder where the events arrive is refused, it names the folder at fault and says why. |
| `pacha test` | Sends a fake event: the cat should answer with a bubble. |
| `pacha seen` | All seen: every session leaves the badge. |
| `pacha quiet on` / `off` | No more bubbles, the badge keeps counting. |
| `pacha discreet on` / `off` | No words coming from a session are shown. A permission's command stays hidden until “Show”, and “Allow” waits for it. |
| `pacha pet` | It purrs. |
| `pacha play` | The laser. |
| `pacha yarn` | The ball of yarn. |
| `pacha home` | Back to its corner. |
| `pacha uninstall` | Disconnects it from Claude Code ([above](#removing-it)). |

## Settings

The round settings button at the bottom of the board. Each choice applies immediately and is kept in `~/.config/pacha/prefs.json`.

| Setting | What it does |
| :-- | :-- |
| **Launch at login** | The switch shows what the system will actually do. |
| **Discreet mode** | Bubbles keep commands and messages to themselves. |
| **Sounds**, **Volume** | On, at 50 % by default ([below](#sounds)). |
| **Auto close** | 5 s to 3 min, or Never. 10 s by default. |
| **Connect to Claude Code** | Until it is done. “Update” when the connection predates answering from the bubble. Then the green pill, with Claude Code's little character (drawn after its terminal logo, an Anthropic trademark, for personal use). |
| **Theme** | Light, dark, or like the system (the default), asked again each time a bubble, the board or this page opens. |
| **Coat** | Taupe (the original cat), black, blue grey, ginger, cream, chocolate. |
| **Pattern** | Patches, solid, tabby, Siamese, tuxedo, calico. |
| **Language** | French, English (the default), Japanese. |

“Auto close” applies to the bubbles without a card, the board and this page. While the mouse is over them, the countdown pauses. A permission bubble without answer buttons stops pausing once another session's request waits behind it.

The program's version is at the bottom of the page.

### Sounds

| Moment | Sound |
| :-- | :-- |
| A session is waiting for you (permission, question) | A meow, longer when it insists, double when it shouts |
| A session stops on an error | A plaintive meow |
| End of turn, or `pacha test` | A “mrrp” |
| Petting | A purr, breath after breath, as long as it lasts |

At most one meow every five seconds. With `pacha quiet on`, no more meows. The purr stays: it answers your hand.

### Language

Bubbles, board and page switch right away. A bubble already shown stays as it was said.

`PACHA_LANGUAGE=fr` (or `en`, `ja`, `auto` for the system's) in the environment changes the starting language, as long as nothing has been chosen in the page.

Japanese is drawn with a system font: Noto Sans CJK on Ubuntu, Yu Gothic or Meiryo on Windows, Hiragino on macOS.

### Settings by file

Two files are reloaded as soon as they change.

`~/.config/pacha/settings.json`, on top of [`data/settings.json`](data/settings.json):

| Key | What it sets | Default |
| :-- | :-- | :-- |
| `height` | Height of the sitting cat, in points | `130` |
| `marginRight`, `marginBottom` | Its distance from the edges, in points | `48`, `0` |
| `life` | `"calm"`: rarer movements, on the spot. `"frozen"`: none, except when a session is waiting for you | `"lively"` |
| `dozeMs` | How long it waits before lying down, in milliseconds | `20000` |
| `yarnAwakeMs` | How long it plays with yarn before its nap, in milliseconds | `180000` |
| `tone` | `"sober"`: plain bubbles instead of polite ones | `"polite"` |

`~/.config/pacha/language-<code>.json` (`fr`, `en`, `ja`), on top of `data/languages/<code>.json`: the bubbles' phrases and their formats (durations, quotes). Same shape as the shipped file, a missing key keeps its shipped phrase. The window's labels (`ui`) cannot be changed there.

## Several screens

On Linux, the cat's floor is the bottom of all your screens side by side, without the dock and the top bar.

- It settles where you left it, on the screen remembered by its name (`DP-1`, `eDP-1`…).
- When a screen is unplugged or turned off, it settles right away in its corner of the main screen, and goes back to its spot when the screen returns.
- With screens stacked one above the other, only the lowest one counts.

On Windows and macOS, it stays on the main screen. There, the cat's whole window takes the clicks (a rectangle a little larger than the cat): during a yarn game, a click right beside the cat ends it.

## How it sees your sessions

```
Claude Code ── event ───────▶ hook ─────────────────▶ …/pacha/events/   ┐
Claude Code ── status line ─▶ wrapper ──────────────▶ …/pacha/status/   ├─▶ pacha-desk reads ─▶ pacha-core decides ─▶ the cat
Claude Code ── registry ────▶ ~/.claude/sessions/                        ┘
```

- **Without connecting**, the registry is enough to know who is working and who is waiting.
- **Connected**, it gets the details: the requested command, the last sentence, ends of turn, errors. With the status line, it also gets the quota and the context. Sessions already open reload their settings on their own.
- **The Claude Code extension for VS Code** (and JetBrains) and **the Code tab of the desktop app** read the same settings: their sessions notify the cat like terminal ones. The documentation does not say whether they run the status line: quota and context may only come from the terminal.
- **claude.ai conversations** leave no trace on the machine: the cat cannot see them.

What the cat never does by itself: block or slow down a session, answer or approve for you, close anything in Claude Code, spin in a loop while idle.
