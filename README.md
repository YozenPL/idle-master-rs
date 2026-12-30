# Idle Master RS

A Rust port of [Idle Master Extended](https://github.com/jonas-med-ett-s/idle_master_extended) for Arch Linux and Arch-based distributions.

The program collects Steam Trading Card drops: it reads your badge pages, finds games that still have cards to drop and makes Steam see them as running, without you having to install or play them.

## Features

- Graphical interface (egui) and a terminal mode (`--cli`)
- Games with less than 2 hours of playtime are idled together (up to 30), the rest one at a time
- Card checks every 15 minutes, every 5 minutes for the last card, every 6 minutes when idling several games
- Countdown to the next check
- Game artwork for a single game, a table with card counts for several games
- Clickable summary that opens the list of all games with remaining drops
- Start, Stop and Skip buttons
- Optional minimize to system tray (uses XWayland on Wayland sessions)
- Blacklist and whitelist (by AppID)
- Sorting by card count, "one game at a time" and "only played games" options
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

## Uninstalling

```sh
~/.local/bin/idle-master-rs-uninstall          # keeps your settings
~/.local/bin/idle-master-rs-uninstall --purge  # removes everything
```

## Differences from the original

There is no pause button, statistics window or "fast mode", and only two languages are available.

## Credits

Based on [Idle Master Extended](https://github.com/jonas-med-ett-s/idle_master_extended), which builds on the original Idle Master. The Rust code was written with the help of Claude (Anthropic).

## Disclaimer

This project is not affiliated with Valve. Idling for cards may violate the Steam Subscriber Agreement. Use it at your own risk.

## License

GPL-2.0, the same as the original project. See `LICENSE`.
