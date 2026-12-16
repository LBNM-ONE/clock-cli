# clock-cli
![Rust](https://img.shields.io/badge/Rust-1.74%2B-orange?logo=rust&logoColor=white)
![Platform](https://img.shields.io/badge/platform-Linux-lightgrey?logo=linux&logoColor=white)
![Interface](https://img.shields.io/badge/interface-terminal-blue)
![License](https://img.shields.io/badge/license-Apache--2.0-blue)

**A minimal, full-screen clock for your terminal.** Big connected block digits, calm colors, and settings you can change without leaving the clock.

![Four clock-cli themes: mono black, forest, ember and midnight](screenshots/collage-mono.png)

## Features

- **Connected digital digits** inspired by a bedside clock, drawn with Unicode blocks.
- **Responsive sizing:** select 20–100% in 10% steps; the clock scales to the terminal, with compact numerals at smaller sizes.
- **Five color themes:** `midnight`, `ember`, `forest`, `violet`, and `mono`.
- **On-screen settings menu** for theme, size, seconds, and 12/24-hour format.
- **Localized date:** weekday and month follow the Linux `LC_ALL`, `LC_TIME`, or `LANG` locale. The weekday starts with a capital letter; an unavailable locale falls back to English.
- **Persistent preferences:** menu changes are saved in the user config directory.
- **Flicker-reduced refresh:** synchronized terminal updates without clearing the screen every second.
- **Keyboard-first controls** and a clean exit that restores the terminal.

## Install

Requires Rust 1.74 or newer and a UTF-8 terminal with ANSI color support.

```sh
cargo install --path .
```

Cargo installs `clock-cli` in `~/.cargo/bin`. Add that directory to your `PATH`, then launch:

```sh
clock-cli
```

To build and run directly from a checkout:

```sh
cargo run --release
```

## Controls

| Key | Action |
| --- | --- |
| `m` | Open or close the settings menu |
| `↑` / `↓` | Select a setting |
| `←` / `→` or `Enter` | Change the selected setting |
| `Esc` | Close the menu, or quit when it is closed |
| `q` | Quit |

The clock shows a two-line date in the upper-left corner. The menu and quit hints stay centered along the bottom edge.

## Command-line options

```text
clock-cli --list-themes
clock-cli --theme ember --12-hour --no-seconds
clock-cli --theme forest --24-hour --seconds
```

Available flags:

- `-t, --theme <NAME>`: choose a theme for this launch.
- `--list-themes`: list themes and exit.
- `--12-hour` / `--24-hour`: override the time format for this launch.
- `--seconds` / `--no-seconds`: show or hide seconds for this launch.
- `--config <PATH>`: use a custom settings file.

## Settings

The menu saves preferences automatically:

- Linux: `~/.config/clock-cli/config.json`
- Or: `$XDG_CONFIG_HOME/clock-cli/config.json`

Settings include the selected theme, whether seconds are shown, the 12/24-hour format, and clock size. Command-line options override saved values for the current launch.

## Screenshots

The collage above shows the mono, forest, ember, and midnight themes. All five original screenshots are included in [`screenshots/`](screenshots/):

- [Violet](screenshots/clock-19-25-19.png)
- [Forest](screenshots/clock-19-25-11.png)
- [Ember](screenshots/clock-19-24-56.png)
- [Midnight](screenshots/clock-19-24-43.png)
- [Mono](screenshots/clock-19-24-32.png)

## Development

```sh
cargo fmt --all -- --check
cargo test
```

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
