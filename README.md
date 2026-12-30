# Idle Master RS

A Rust port of [Idle Master Extended](https://github.com/jonas-med-ett-s/idle_master_extended) for Arch Linux and Arch-based distributions.

The program collects Steam Trading Card drops: it reads your badge pages, finds games that still have cards to drop and makes Steam see them as running, without you having to install or play them.

## Features

- Graphical interface (egui) and a terminal mode (`--cli`)
- Games with less than 2 hours of playtime are idled together (up to 30), the rest one at a time
- **Fast Mode** (`fast_drop`): automated Step 1 / Step 2 cycling to trigger card drops faster (with an optional 3-hour Step 1 wait for new accounts or accounts with refunds)
- Card checks every 15 minutes, every 5 minutes for the last card, every 6 minutes when idling several games (standard mode)
- Countdown to the next check
- Game artwork for a single game, a table with card counts for several games
- Clickable summary that opens the list of all games with remaining drops
- Start, Stop and Skip buttons
- Optional minimize to system tray (forces XWayland on Wayland sessions and synchronizes `_NET_WM_STATE_SKIP_TASKBAR` for reliable taskbar hiding in KDE Plasma)
- Blacklist and whitelist (by AppID)
- Sorting by card count, "one game at a time" and "only played games" options
- English and Polish interface, light and dark theme
- Closes itself when there are no more cards (can be turned off)

## Fast Mode

When **Fast Mode** is enabled in the GUI (or `fast_drop = true` in `config.toml`), the idler runs in two alternating phases:

1. **Step 1:**
   - Idles all eligible games simultaneously (up to 30) for **5 minutes** — or **3 hours (180 minutes)** if the *Step 1: wait 3 hours instead of 5 min (new accounts / refunds)* option (`fast_drop_3h = true`) is enabled.
   - Stops the idler and waits **1 minute**.
   - Idles each game individually for **~10 seconds** to trigger the first card drop of each set.
   - Switches back to idling all games together (Step 2).

2. **Step 2:**
   - Idles all remaining eligible games simultaneously for **30 minutes**.
   - Stops the idler and waits **1 minute**.
   - Idles each game individually for **~10 seconds** to trigger the next card drop of each set.
   - Repeats Step 2 until all cards have dropped.

*Note:* For newer accounts or accounts that have recently refunded a game, Steam typically requires a 3-hour wait before the first card drop — enable the 3-hour option in that case.

## Requirements

- Arch Linux or a derivative
- The native Steam client, running and logged in
- `rust` (or `rustup`) and `base-devel`

## Installation

```sh
sudo pacman -S --needed rust base-devel
git clone https://github.com/YozenPL/idle-master-rs
cd idle-master-rs
./install.sh
```

Then start **Idle Master RS** from your application menu.

To keep the computer awake while idling:

```sh
systemd-inhibit --what=sleep ~/.local/bin/idle-master-rs
```

## Signing in

1. Log in to [steamcommunity.com](https://steamcommunity.com) in your browser.
2. Open the developer tools (F12) and find the cookies for that site.
3. In the program, open **⚙ Settings** and paste `steamLoginSecure` (`sessionid` and `steamparental` are optional).

The cookie expires quickly, so you will have to paste a new one from time to time.

**Never share these cookies.** They give access to your account. They are stored in plain text in `~/.config/idle-master-rs/config.toml`, readable only by your user.

## System Tray Notes (KDE Plasma)

- On Wayland sessions, when `minimize_to_tray` is enabled, `WAYLAND_DISPLAY` and `WAYLAND_SOCKET` are unset in `main()` before `eframe`/`winit` initialization so the window uses XWayland.
- On X11/XWayland, `withdraw()` sets `_NET_WM_STATE_SKIP_TASKBAR`, flushes and calls `conn.sync()` before unmapping the window to avoid race conditions with KWin.

## Screenshots
<img width="479" height="489" alt="obraz" src="https://github.com/user-attachments/assets/d6e1ba38-445a-4120-894e-68ddc00f9b1f" /> <img width="478" height="494" alt="obraz" src="https://github.com/user-attachments/assets/a15e262c-3229-42a2-b67b-5c92d7382bc8" />



## Uninstalling

```sh
~/.local/bin/idle-master-rs-uninstall          # keeps your settings
~/.local/bin/idle-master-rs-uninstall --purge  # removes everything
```

## Differences from the original

There is no pause button or statistics window, and only two languages are available (English and Polish).

## Credits

Based on [Idle Master Extended](https://github.com/jonas-med-ett-s/idle_master_extended), which builds on the original Idle Master. The Rust code was written with the help of Claude (Anthropic).

## Disclaimer

This project is not affiliated with Valve. Idling for cards may violate the Steam Subscriber Agreement. Use it at your own risk.

## License

GPL-2.0, the same as the original project. See `LICENSE`.
