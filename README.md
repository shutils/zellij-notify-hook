<div align="right">

**English** | [日本語](README.ja.md)

</div>

# zellij-notify-hook

A lightweight, OS-agnostic Zellij WASM plugin that subscribes to `PaneAttentionChanged` events and runs a configured shell command whenever an unfocused pane triggers a bell, notification (`OSC 9` / `OSC 99` / `OSC 777`), or task completion event.

Useful for getting desktop notifications, sounds, or webhook alerts from long-running commands and AI coding agents (Antigravity CLI, Claude Code, Codex CLI, etc.) running inside Zellij.

## Features

- Listens to Zellij's native `PaneAttentionChanged` and `PaneUpdate` events (requires Zellij v0.46+).
- Ignores muted or already-seen panes and deduplicates repeated notifications.
- Runs any shell command via `sh -c` with rich context in environment variables (logs events only when `command` is omitted).
- Supports filtering by `statuses` and `sources`.

## Build

Requires Rust with the `wasm32-wasip1` target:

```bash
rustup target add wasm32-wasip1
cargo build --release --target wasm32-wasip1
```

Build artifact:
`target/wasm32-wasip1/release/zellij-notify-hook.wasm`

## Configuration (`~/.config/zellij/config.kdl`)

Add the plugin under `load_plugins` and specify `command`:

```kdl
load_plugins {
    // Replace /path/to with the actual absolute path to the built .wasm file
    "file:/path/to/zellij-notify-hook/target/wasm32-wasip1/release/zellij-notify-hook.wasm" {
        // Shell command executed via `sh -c` (logs only when omitted)
        command "notify-send \"$ZELLIJ_NOTIFY_TITLE\" \"$ZELLIJ_NOTIFY_BODY\""

        // Comma-separated AttentionStatus values (default: "needs_you,done,failed")
        // Available: needs_you, failed, done, quiet, new_output, working, idle
        statuses "needs_you,done,failed"

        // Optional AttentionSource filter (all sources allowed when omitted)
        // Available: program_status, notification, bell, command_pane, shell_command, foreground_process, idle_rule, watch, unseen_output
        // An empty or unrecognized entry disables notifications and reports a configuration error.
        // sources "notification,bell,program_status"
    }
}
```

On first load, Zellij will prompt you to grant `ReadApplicationState` and `RunCommands`.

### Environment Variables

The `command` receives the following environment variables:

| Variable | Description |
| :--- | :--- |
| `ZELLIJ_NOTIFY_TITLE` | `Zellij (<pane title>)` |
| `ZELLIJ_NOTIFY_BODY` | Notification text (falls back to `status: <status>` if empty) |
| `ZELLIJ_NOTIFY_STATUS` | `needs_you`, `done`, `failed`, etc. |
| `ZELLIJ_NOTIFY_SOURCE` | `notification`, `bell`, `program_status`, etc. |
| `ZELLIJ_NOTIFY_PANE_ID` | e.g., `terminal_0` |
| `ZELLIJ_NOTIFY_PANE_TITLE` | Current pane title |

---

## Recipes

### Linux (`notify-send`)

```kdl
command "notify-send \"$ZELLIJ_NOTIFY_TITLE\" \"$ZELLIJ_NOTIFY_BODY\""
```

### macOS (`osascript` / `terminal-notifier`)

Using built-in `osascript`:
```kdl
command "osascript -e 'display notification (system attribute \"ZELLIJ_NOTIFY_BODY\") with title (system attribute \"ZELLIJ_NOTIFY_TITLE\")'"
```

Using `terminal-notifier`:
```kdl
command "terminal-notifier -title \"$ZELLIJ_NOTIFY_TITLE\" -message \"$ZELLIJ_NOTIFY_BODY\""
```

### WSL / Windows (`powershell.exe` + BurntToast)

1. Install [BurntToast](https://github.com/Windos/BurntToast) in Windows PowerShell:
   ```powershell
   Install-Module -Name BurntToast -Scope CurrentUser
   ```
2. Save this executable wrapper as `~/.local/bin/wsl-toast-notify`. It uses `WSLENV` to pass the notification text to Windows as data:
   ```bash
   #!/usr/bin/env bash
   # ~/.local/bin/wsl-toast-notify
   export WSLENV="${WSLENV:+$WSLENV:}ZELLIJ_NOTIFY_TITLE/w:ZELLIJ_NOTIFY_BODY/w"
   exec powershell.exe -NoProfile -Command '$ErrorActionPreference = [System.Management.Automation.ActionPreference]::Stop; New-BurntToastNotification -Text $env:ZELLIJ_NOTIFY_TITLE, $env:ZELLIJ_NOTIFY_BODY'
   ```
   ```kdl
   command "~/.local/bin/wsl-toast-notify"
   ```
   - **Tip (`appendWindowsPath = false`)**: If Windows `PATH` is not inherited in WSL, symlink `powershell.exe` keeping the `.exe` extension and restart your Zellij session:
     ```bash
     ln -s /mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe ~/.local/bin/powershell.exe
     ```

---

## Verification

Failed notification commands are logged with their pane ID and exit code in the plugin view and Zellij's log.

1. Run the following in a pane and switch to another tab within 3 seconds:
   ```bash
   sleep 3 && printf '\e]9;Zellij notification test\a'
   ```
2. To inspect recent event logs in a pane:
   ```bash
   zellij action start-or-reload-plugin file:./target/wasm32-wasip1/release/zellij-notify-hook.wasm
   ```
