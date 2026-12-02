<div align="right">

[English](README.md) | **日本語**

</div>

# zellij-notify-hook

Zellij の `PaneAttentionChanged` イベントを購読し、非フォーカスのペインでベル・通知（`OSC 9` / `OSC 99` / `OSC 777`）・完了イベントなどが発生したときに任意のシェルコマンドを実行する、OS 非依存の軽量 Zellij WASM プラグインです。

Zellij 上で長時間実行コマンドや複数の AI コーディングエージェント（Antigravity CLI、Claude Code、Codex CLI など）を動かす際に、デスクトップ通知やサウンド・Webhook 通知を共通でフックする用途に適しています。

## 特徴

- Zellij ネイティブの `PaneAttentionChanged` / `PaneUpdate` イベントを購読（Zellij v0.46 以降が必要）。
- ミュート済み／既読（`seen`）のペインを除外し、同一内容の連続発火を重複排除。
- `sh -c` 経由で任意のコマンドを実行し、通知コンテキストを環境変数として渡す（`command` 未指定時はログ記録のみ）。
- `statuses` や `sources` によるフィルタリングに対応。

## ビルド

Rust の `wasm32-wasip1` ターゲットが必要です：

```bash
rustup target add wasm32-wasip1
cargo build --release --target wasm32-wasip1
```

成果物:
`target/wasm32-wasip1/release/zellij-notify-hook.wasm`

## 設定方法（`~/.config/zellij/config.kdl`）

`load_plugins` にプラグインを追加し、`command` を指定します：

```kdl
load_plugins {
    // ビルドした .wasm ファイルの実際の絶対パスに置き換えてください
    "file:/path/to/zellij-notify-hook/target/wasm32-wasip1/release/zellij-notify-hook.wasm" {
        // `sh -c` で実行するシェルコマンド（未指定時はログ記録のみ）
        command "notify-send \"$ZELLIJ_NOTIFY_TITLE\" \"$ZELLIJ_NOTIFY_BODY\""

        // 通知対象とする AttentionStatus（カンマ区切り、デフォルト: "needs_you,done,failed"）
        // 指定可能: needs_you, failed, done, quiet, new_output, working, idle
        statuses "needs_you,done,failed"

        // 通知元で絞りたい場合（未指定時はすべて対象）
        // 指定可能: program_status, notification, bell, command_pane, shell_command, foreground_process, idle_rule, watch, unseen_output
        // 空の項目や不明な値があると、設定エラーを記録して通知を停止します。
        // sources "notification,bell,program_status"
    }
}
```

初回ロード時に Zellij から `ReadApplicationState` と `RunCommands` の許可を求められます。案内に従って許可してください。

### 渡される環境変数

`command` には以下の環境変数が渡されます：

| 変数名 | 内容 |
| :--- | :--- |
| `ZELLIJ_NOTIFY_TITLE` | `Zellij (<ペインタイトル>)` |
| `ZELLIJ_NOTIFY_BODY` | 通知テキスト（空の場合は `status: <status>`） |
| `ZELLIJ_NOTIFY_STATUS` | `needs_you`, `done`, `failed` など |
| `ZELLIJ_NOTIFY_SOURCE` | `notification`, `bell`, `program_status` など |
| `ZELLIJ_NOTIFY_PANE_ID` | `terminal_0` など |
| `ZELLIJ_NOTIFY_PANE_TITLE` | 現在のペインタイトル |

---

## Recipes（環境別の設定例）

### Linux（`notify-send`）

```kdl
command "notify-send \"$ZELLIJ_NOTIFY_TITLE\" \"$ZELLIJ_NOTIFY_BODY\""
```

### macOS（`osascript` / `terminal-notifier`）

標準の `osascript` を使う場合：
```kdl
command "osascript -e 'display notification (system attribute \"ZELLIJ_NOTIFY_BODY\") with title (system attribute \"ZELLIJ_NOTIFY_TITLE\")'"
```

`terminal-notifier` を使う場合：
```kdl
command "terminal-notifier -title \"$ZELLIJ_NOTIFY_TITLE\" -message \"$ZELLIJ_NOTIFY_BODY\""
```

### WSL / Windows（`powershell.exe` + BurntToast）

1. Windows 側の PowerShell で [BurntToast](https://github.com/Windos/BurntToast) をインストール：
   ```powershell
   Install-Module -Name BurntToast -Scope CurrentUser
   ```
2. 次のラッパーを `~/.local/bin/wsl-toast-notify` に保存し、実行権限を付けます。タイトルと本文は `WSLENV` 経由で Windows 側に渡します。
   ```bash
   #!/usr/bin/env bash
   # ~/.local/bin/wsl-toast-notify
   export WSLENV="${WSLENV:+$WSLENV:}ZELLIJ_NOTIFY_TITLE/w:ZELLIJ_NOTIFY_BODY/w"
   exec powershell.exe -NoProfile -Command '$ErrorActionPreference = [System.Management.Automation.ActionPreference]::Stop; New-BurntToastNotification -Text $env:ZELLIJ_NOTIFY_TITLE, $env:ZELLIJ_NOTIFY_BODY'
   ```
   ```kdl
   command "~/.local/bin/wsl-toast-notify"
   ```
   - **補足（`appendWindowsPath = false` の場合）**: WSL に Windows の `PATH` が引き継がれていない環境では、`.exe` 拡張子を残したまま `powershell.exe` へのシンボリックリンクを作成し、Zellij セッションを起動し直してください：
     ```bash
     ln -s /mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe ~/.local/bin/powershell.exe
     ```

---

## 動作確認

通知コマンドが失敗すると、ペイン ID と終了コードがプラグイン画面と Zellij のログに記録されます。

1. ペイン内で以下を実行し、**3秒以内に別のタブへ切り替えて**待ちます。
   ```bash
   sleep 3 && printf '\e]9;Zellij notification test\a'
   ```
2. 直近のイベントログをペインで確認したい場合：
   ```bash
   zellij action start-or-reload-plugin file:./target/wasm32-wasip1/release/zellij-notify-hook.wasm
   ```
