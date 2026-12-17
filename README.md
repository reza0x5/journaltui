<p align="center">
  <img src="assets/journaltui-banner.svg" alt="JOURNALTUI — a simple TUI for journalctl logs" width="100%">
</p>

# journaltui

A simple terminal UI for reading `journalctl` logs. Logs are easier to read, and common filters are built into the screen so you don't have to type flags by hand.

## Features

- Clean log view: time, colored priority, source/unit, and wrapped messages.
- Sidebar options: time range, priority, source (kernel/user), unit picker, boot picker, line limit, order, and follow mode.
- Quick search across messages and all journal fields.
- Detail view with every field of a log entry.
- Errors shown inside the UI instead of crashing.

## Install

```bash
cargo install --path .
```

## Run

```bash
journaltui
```

Or run it directly:

```bash
cargo run --release
```

## Keys

| Key | Action |
| --- | --- |
| `↑`/`↓` or `j`/`k` | Move through logs (or options in the sidebar) |
| `Tab` | Switch between logs and the Options sidebar |
| `←`/`→` | Change an option value |
| `Enter` | Open log detail / open picker / apply option |
| `/` | Search logs (`Enter` to apply, `Esc` to cancel) |
| `Esc` | Clear search / go back |
| `f` | Toggle follow (auto-refresh every 2s) |
| `r` | Refresh now |
| `?` | Help |
| `q` or `Ctrl+C` | Quit |

## Notes

If you get a permission error, add your user to the `systemd-journal` group:

```bash
sudo usermod -aG systemd-journal $USER
# log out and log back in
```

The Unit filter lists systemd units only.
