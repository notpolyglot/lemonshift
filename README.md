<p align="center">
  <img src="docs/images/icon.png" width="128" alt="LemonShift icon">
</p>

<h1 align="center">LemonShift</h1>

A tiny menu-bar blue light filter for macOS. In the evening it gently warms your screen, ramping up over an hour, and fades back out in the morning. It's lighter and more adjustable than Night Shift.

> [!NOTE]
> **This app is vibe coded.** It was built by describing what I wanted to an AI coding assistant ([Claude Code](https://claude.com/claude-code)) and iterating on the results. It works and I use it, but expect rough edges, and read the code before trusting it with anything important.

<p align="center">
  <img src="docs/screenshots/settings.png" alt="LemonShift settings: turn on at 21:00, off at 07:00, start at 60%, end at 85%, warm up over 1 hour" width="420">
</p>

## Features

- **Schedule with a warm-up:** turns on at 21:00 at 60%, warms gradually to 85% over an hour, and turns off at 07:00 with a gentle 20-minute fade. Every value is adjustable in Settings.
- **Three modes** from the menu bar: **Auto (Schedule)**, **Always On** (uses the *End at* strength) and **Off**.
- **Live preview:** drag a slider in Settings and the screen shows that warmth while you drag.
- **Strength in Kelvin:** shown as a percentage and a colour temperature, from 6500 K (off) down to 1200 K (very warm).
- **Every display:** works on all connected displays and re-applies itself after sleep, wake or plugging in a monitor.
- **No overlay:** it adjusts each display's gamma curve with public CoreGraphics APIs, so it uses no GPU or overlay window. If the app quits or crashes, macOS restores normal colours automatically.
- **Open at Login:** turned on automatically the first time you run it, and toggleable from the menu or Settings.
- **Native and tiny:** a Rust app driving AppKit directly, with no Electron or web views.

## Install

Requires **macOS 11 or later**.

**Download:** grab `LemonShift.dmg` from [Releases](https://github.com/notpolyglot/lemonshift/releases), open it, and drag **LemonShift** onto **Applications**. The app isn't notarized (it's a free side project), so the first time you open it macOS will block it. Go to **System Settings → Privacy & Security** and click **Open Anyway**. Settings opens on first launch; after that, open LemonShift again (or use the menu bar icon → Settings…) to change the schedule.

**Build it yourself** (needs [Rust](https://rustup.rs) and the Xcode Command Line Tools):

```bash
git clone https://github.com/notpolyglot/lemonshift.git
cd lemonshift
scripts/build-app.sh --install   # builds LemonShift.app and copies it to ~/Applications
```

Or `scripts/build-app.sh --dmg` to make an installer disk image, or `--run` to build and launch.

## Docs

See [`docs/`](docs/README.md): [how it works](docs/architecture.md), [building](docs/building.md) and [releasing](docs/releasing.md).

## License

[MIT](LICENSE): free to use, change and share, including in your own projects.

---

## 🍋 Lemon Mac App Collection

LemonShift is part of a little collection of minimal, slightly goofy macOS apps.

| App | What it is |
|---|---|
| [🍋 LemonFile](https://github.com/notpolyglot/lemonfile) | A minimal file explorer for macOS |
| [🍋 LemonSmartNotes](https://github.com/notpolyglot/lemonsmartnotes) | Menu-bar notes with next-morning reminders |
| **🍋 LemonShift** | Blue light filter |
| [🍋 LemonMusic](https://github.com/notpolyglot/lemonmusic) | Light, fast music player for a folder of music |
