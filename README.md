# Idle Master RS

A Rust port of [Idle Master Extended](https://github.com/jonas-med-ett-s/idle_master_extended) for Arch Linux and Arch-based distributions.

The program collects Steam Trading Card drops: it reads your badge pages, finds games that still have cards to drop and makes Steam see them as running, without you having to install or play them.

## Features

- Graphical interface (egui) and a terminal mode (`--cli`)
- **Fast Drop mode (Step 1 / Step 2):**
  - **Step 1:** Idles all games simultaneously (up to 30) for 5 minutes (or 3 hours for newer accounts / accounts that have refunded a game), stops idling, waits 1 minute, then idles each game individually for about 10 seconds to trigger the first card drop of each set before switching back to idling all.
  - **Step 2:** Idles all games simultaneously for 30 minutes, stops idling, waits 1 minute, then idles each game individually for about 10 seconds to trigger the next card drop of each set. Repeats until all cards have dropped.
- Standard mode: games with less than 2 hours of playtime are idled together (up to 30), the rest one at a time
- Card checks every 15 minutes, every 5 minutes for the last card, every 6 minutes when idling several games
- Countdown to the next check
- Game artwork for a single game, a table with card counts for several games
- Clickable summary that opens the list of all games with remaining drops
- Start, Stop and Skip buttons
- Optional minimize to system tray (switches to XWayland before initializing `eframe`/`winit` on Wayland sessions, uses `_NET_WM_STATE_SKIP_TASKBAR` with X11 `sync()` and direct `unmap_window`/`map_window` handling for reliable hiding in KDE Plasma)
- Blacklist and whitelist (by AppID)
- Sorting by card count, "one game at a time", "only played games" and "Fast Drop" options
- English and Polish interface, light and dark theme
- Closes itself when there are no more cards (can be turned off)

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

## Fast Drop Mode (Step 1 / Step 2)

You can enable **Fast Drop** directly in the main window:

- **`fast_drop`** — enables the Step 1 / Step 2 cycle instead of the standard idling loop.
- **`fast_drop_3h`** — changes the Step 1 simultaneous idling wait time from **5 minutes** to **3 hours (180 minutes)**, which is required for newer accounts or accounts that have recently refunded a game.

## Uninstalling

```sh
~/.local/bin/idle-master-rs-uninstall          # keeps your settings
~/.local/bin/idle-master-rs-uninstall --purge  # removes everything
```

## Differences from the original

There is no pause button or statistics window, and only two languages are available.

## Credits

Based on [Idle Master Extended](https://github.com/jonas-med-ett-s/idle_master_extended), which builds on the original Idle Master. The Rust code was written with the help of Claude (Anthropic).

## Disclaimer

This project is not affiliated with Valve. Idling for cards may violate the Steam Subscriber Agreement. Use it at your own risk.

## License

GPL-2.0, the same as the original project. See `LICENSE`.