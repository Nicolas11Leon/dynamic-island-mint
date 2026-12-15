# Dynamic Island Mint (`liquid-island`)

A lightweight, 60 FPS, customizable **Dynamic Island** for Linux (built for **X11 / Linux Mint Cinnamon**, GTK3 + Cairo + Rust).

Designed to be ultra-light on memory (~15–25 MB RAM) while delivering Apple-inspired spring physics, **Liquid Glass** aesthetics, and full desktop integration.

## Features

- **Always-Visible Clock (Default):** Clean pill centered at the top of your primary monitor (12h/24h + optional seconds).
- **Liquid Glass & Themes:** Built-in `Liquid Glass`, `Obsidian OLED`, `Frosted Light`, and `Custom` presets with specular highlights, adaptive album-art glow, and adjustable opacity.
- **Music & Media (MPRIS2):** Auto-detects Spotify, Brave/Chrome/Firefox, VLC, etc., with mini album art, live animated equalizer bars, progress bar, and interactive Play/Pause/Prev/Next controls.
- **Notifications & Calls (D-Bus):** Passively monitors `org.freedesktop.Notifications` without breaking your native notification daemon, plus smart incoming-call detection (WhatsApp, Telegram, Discord, Meet, Zoom) with a pulsing call timer pill.
- **Volume OSD & Mic Privacy Dot:** Instant `pactl` volume overlay, scroll-on-pill volume adjustment, and a live orange privacy dot whenever your microphone is active.
- **Quick Hub & Pomodoro Timer:** Click the pill anytime to view date, seconds clock, interactive volume slider, a 25-minute timer, and live **Settings** (`~/.config/liquid-island/config.toml`).
- **100% Click-Through Margins:** Uses X11/GDK input-shape masking so transparent areas around the pill never block clicks on windows behind it.

## Requirements (Debian / Ubuntu / Linux Mint)

```bash
sudo apt install build-essential pkg-config libgtk-3-dev libdbus-1-dev libssl-dev pulseaudio-utils
```

## Build, Install & Autostart

```bash
./install.sh
```

Or build manually:

```bash
cargo build --release
./target/release/liquid-island
```

## Configuration

Edit settings directly from the pill (**Click pill -> `⚙ Config`**) or manually at:

`~/.config/liquid-island/config.toml`

## License

MIT
