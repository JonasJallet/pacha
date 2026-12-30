<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/bubble-dark.png">
  <img src="docs/readme/bubble-light.png" width="324" alt="The cat waves under its bubble: “May I run this?”, a command, and two buttons, Deny and Allow">
</picture>

# Pacha

**A cat on your desktop that watches over your Claude Code sessions.**

It tells you which session needs you, and you answer from its bubble.<br>
The rest of the time, it lives its cat life.

[Install](#install) · [What it tells you](#what-it-tells-you) · [Play with it](#play-with-it) · [User guide](GUIDE.md) · [Releases](https://github.com/JonasJallet/pacha/releases)

`Linux` · `Rust` · `English, French, Japanese`

</div>

---

<table>
<tr>
<td align="center" width="33%"><img src="docs/readme/call.webp" width="250" alt="Paw raised, it calls you"><br><b>It calls you</b><br><sub>when a session is waiting for you</sub></td>
<td align="center" width="33%"><img src="docs/readme/joy.webp" width="250" alt="It jumps for joy"><br><b>It cheers</b><br><sub>when a session has finished</sub></td>
<td align="center" width="33%"><img src="docs/readme/sleep.webp" width="250" alt="It yawns, lies down as a loaf and falls asleep"><br><b>It sleeps</b><br><sub>when nothing is running</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/readme/rest.webp" width="250" alt="It tilts its head, then washes"><br><b>It lives</b><br><sub>it washes, stretches, looks around</sub></td>
<td align="center"><img src="docs/readme/purr.webp" width="250" alt="The pointer strokes its head, it closes its eyes and leans into it"><br><b>It purrs</b><br><sub>when you rub it with the mouse</sub></td>
<td align="center"><img src="docs/readme/coats.png" width="196" alt="The 36 combinations of coats and patterns"><br><b>You pick its coat</b><br><sub>6 colours, 6 patterns</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/readme/laser.webp" width="250" alt="It chases the red dot, crouches and pounces on it"><br><b>It hunts the laser</b><br><sub>across all your screens</sub></td>
<td align="center"><img src="docs/readme/yarn.webp" width="250" alt="It swats a ball of yarn, then sits up to juggle it with both paws"><br><b>It plays with yarn</b><br><sub>on its own, while you work</sub></td>
<td align="center"><img src="docs/readme/carried.webp" width="250" alt="Picked up by the scruff, it dangles, then lands"><br><b>You can carry it</b><br><sub>and drop it on any screen</sub></td>
</tr>
</table>

## Install

For Ubuntu 22.04 or later and Debian 12 or later (amd64):

```bash
sudo wget -O /etc/apt/sources.list.d/pacha.sources https://jonasjallet.github.io/pacha/pacha.sources
sudo apt update
sudo apt install pacha
```

Then:

1. Open **Pacha** from your applications menu. From then on, it starts with your session.
2. Click **Connect** in its first bubble, so that it hears from Claude Code. Your settings are backed up first.

New versions come with the updates of your system.

<details>
<summary><b>Uninstall</b></summary>

<br>

In this order, so that Claude Code gets its own settings back before the program goes:

```bash
pacha uninstall
pacha stop
sudo apt remove pacha
sudo rm /etc/apt/sources.list.d/pacha.sources
```

</details>

<details>
<summary><b>Build it yourself</b></summary>

<br>

You need [Rust](https://rustup.rs) and `sudo apt install build-essential`. From this repository:

```bash
tools/package-deb.sh
```

It makes `dist/pacha_<version>_amd64.deb`, which installs on a system as recent as yours, or newer.

</details>

## What it tells you

| The cat | Your sessions |
| :-- | :-- |
| Asleep | Nothing is running |
| Awake and busy | A session is working |
| Waves, meows, a **red** badge | A session is waiting for your permission or your answer |
| Hops for joy, a **blue** badge | A session has finished its turn |
| Ears down | A session stopped on an error |

**Answer from the bubble.** Allow or deny a permission, or pick an answer to a question, without looking for the right terminal. The bubble shows the whole command, or the file and its change, before you decide. The cat never answers for you, and never blocks or slows down a session.

**Click on the cat** to open its board: every session, its state, and your quota.

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/board-dark.png">
  <img src="docs/readme/board-light.png" width="328" alt="The board: three sessions with their state, the quota, and the Laser, Yarn and Its corner buttons">
</picture>
&nbsp;&nbsp;
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/settings-dark.png">
  <img src="docs/readme/settings-light.png" width="324" alt="The settings: launch at login, discreet mode, sounds, theme, coat, pattern and language">
</picture>
</div>

## Play with it

| What you do | What it does |
| :-- | :-- |
| Rub it with the mouse, or scroll on it | It purrs |
| Click and hold | It hangs from your pointer, and lands where you let go |
| Middle click | It chases a red dot that follows your mouse |
| “Yarn”, in its board | It plays with a ball of yarn |
| “Its corner”, in its board | It goes back to its place |

## Useful commands

| Command | What it does |
| :-- | :-- |
| `pacha status` | Says whether it runs, whether it is connected, and what it sees |
| `pacha test` | Sends a fake event, to check that it answers |
| `pacha quiet on` | No more bubbles, the badge keeps counting (`off` to go back) |
| `pacha discreet on` | Hides the words of your sessions, handy when you share your screen (`off` to go back) |
| `pacha stop` / `pacha start` | Stops it, starts it again |

## Learn more

- [GUIDE.md](GUIDE.md): everything the cat does, its settings, its games, several screens.
- [ARCHITECTURE.md](ARCHITECTURE.md): how the program is cut, and the way an event takes to the cat.
- [DEVELOPMENT.md](DEVELOPMENT.md): building, tests, what it costs, known limits.

## Licence

The code is under the [MIT licence](LICENSE), © 2026 Jonas Jallet.
