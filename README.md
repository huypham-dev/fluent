# Fluent

A tray app for macOS and Windows that acts on selected text in any app. Select text,
choose an action, and read the result in a popup. The app never pastes or sends
anything.

![Fluent drafts a reply, explains a message and translates it, each from a text selection](docs/demo.gif)

| Action | Result |
|---|---|
| Draft reply | A reply in the language of the selected text. Ask for changes in a conversation that keeps the earlier drafts. |
| Explain | An explanation in your primary language. It is read-only, and you can ask follow-up questions. |
| Translate | Primary language to secondary language; any other language to primary. It is read-only, and you can ask for a rewrite. |

Selected text is sent to Anthropic through the Claude Code CLI, only after you choose
an action. The app stores no selected text or results.

## Requirements

- macOS or Windows
- Claude Code CLI, logged in. The path can be changed in settings. The default path is:
  - macOS: `~/.local/bin/claude`
  - Windows: `%USERPROFILE%\.local\bin\claude.exe`

## Download and install

### Install with one command

On macOS, paste this into Terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/huypham-dev/fluent/main/install.sh | bash
```

On Windows, paste this into PowerShell:

```powershell
irm https://raw.githubusercontent.com/huypham-dev/fluent/main/install.ps1 | iex
```

The command downloads the latest release for your computer, installs it, and opens the
app. To see what it runs first, read [install.sh](install.sh) or [install.ps1](install.ps1).
On macOS, you still turn on Fluent under System Settings > Privacy & Security >
Accessibility when the app asks.

### Download an installer

Or download the installer for your computer:

| Computer | Download |
|---|---|
| Mac with Apple silicon (M1 or later) | [Fluent-0.0.10-arm64.dmg](https://github.com/huypham-dev/fluent/releases/download/v0.0.10/Fluent-0.0.10-arm64.dmg) |
| Mac with an Intel processor | [Fluent-0.0.10.dmg](https://github.com/huypham-dev/fluent/releases/download/v0.0.10/Fluent-0.0.10.dmg) |
| Windows (64-bit) | [Fluent.Setup.0.0.10.exe](https://github.com/huypham-dev/fluent/releases/download/v0.0.10/Fluent.Setup.0.0.10.exe) |

Newer versions, if any, are on the [latest release](https://github.com/huypham-dev/fluent/releases/latest) page.

To check which Mac you have, open the Apple menu and choose **About This Mac**.

The installers are not signed, so your computer shows a warning the first time.

### macOS

1. Open the `.dmg` file and drag Fluent to Applications.
2. Open Fluent from Applications. If macOS blocks it, go to System Settings >
   Privacy & Security and choose **Open Anyway**.
3. When the app asks, turn on Fluent under System Settings > Privacy & Security >
   Accessibility.

The app runs from the menu bar and has no Dock icon. If macOS asks for the Accessibility
permission again after an update, turn it off and on again.

### Windows

1. Run the `.exe` file. If SmartScreen appears, choose **More info**, then **Run anyway**.
2. The app installs and opens by itself, and runs from the system tray.

Security software may warn that the app monitors mouse input, because this is how it
detects a selection.

### Updates

The app does not update itself. To update, run the install command again, or download
and install the latest release.

### Updating from TextActions

Fluent was called TextActions before version 0.0.2. Fluent installs as a new app and
copies your settings and style file the first time it opens. Afterward:

1. Quit TextActions and remove it. On macOS, delete it from Applications. On Windows,
   uninstall it under Settings > Apps.
2. On macOS, turn on Fluent under System Settings > Privacy & Security > Accessibility.

## Build from source

Fluent is written in Rust with a [Slint](https://slint.dev) UI. Building requires the Rust
toolchain from [rustup](https://rustup.rs):

```bash
cargo run
```

Build a disk image into `release/` on a Mac:

```bash
scripts/bundle-mac.sh aarch64-apple-darwin
```

```bash
scripts/bundle-mac.sh x86_64-apple-darwin
```

Build the Windows installer on Windows, with [NSIS](https://nsis.sourceforge.io) installed:

```bash
cargo build --release --target x86_64-pc-windows-msvc
```

```bash
makensis /DVERSION=0.0.5 installer/fluent.nsi
```

When you run the app with `cargo run` on macOS, the Accessibility permission may apply
to your terminal.

## Using the app

After you select text with the mouse, an icon bar appears near the pointer. After you
select text with the keyboard, press the hotkey instead. The default hotkey is
`Control+Alt+R`.

The icon bar can also appear after a mouse drag that selected nothing, because the app
does not read the selection until you choose an action. If nothing is selected, choosing
an action does nothing. On macOS, the hotkey checks for a selection first by simulating a
copy, then restores your clipboard, and shows nothing if no text is selected. On Windows,
the hotkey always shows the bar, because the simulated copy could interrupt a command
running in a terminal.

The hotkey, the model for each action, CLI path, languages, and automatic icon bar can be
changed under **Settings…** in the tray menu. Every action uses Sonnet by default; choose
Opus for the most capable model, or Haiku for faster responses.

Each action has its own tab in Settings, with its model, prompt, and up to four quick
buttons. In a prompt, `{primary}` and `{secondary}` stand for your languages. Fluent adds
its own rules after your prompt, such as treating the selected text as data. **Reset to
default** brings the original prompt and buttons back. To make drafted replies sound like
you, describe your role and how you write in the Draft prompt.

## Keys in the popup

| Key | In the result | In the input field |
|---|---|---|
| Enter | Copy and close (Draft reply) | Send the instruction or question; when empty, copy and close (Draft reply) |
| Esc | Close | Close |

## Tests

```bash
cargo test
```

This command calls the real CLI and uses real usage:

```bash
FLUENT_LIVE=1 cargo test live -- --ignored --nocapture
```

## Releasing

1. Update the version in `Cargo.toml` (and `Cargo.lock`, which `cargo build` updates), and
   the download links in this README, then commit to `main`.
2. Tag that commit and push the tag, for example `git tag v0.0.4` and
   `git push origin v0.0.4`.
3. The Release workflow checks the version, runs the tests, builds the installers, and
   creates a draft release with them.
4. Edit the notes in the draft, try the installers, and publish it. The install commands
   keep serving the previous release until you publish.

## Manual checklist

Run these on each OS, in Slack, Chrome, Mail or Outlook, VS Code, and Word:

- [ ] Clicking an icon keeps focus in the source app.
- [ ] Simulated copy reaches the source app.
- [ ] The original clipboard is restored after capture and after Esc.
- [ ] Focus returns to the source app when the popup closes with Esc, the close button,
      or Copy.
- [ ] The popup opens under the selection, or above it near the bottom of the screen,
      with its arrow pointing at the selection.
- [ ] A click outside the popup closes it.
- [ ] Enter and Esc while composing Vietnamese text do not copy or close.
- [ ] With a Vietnamese input method, one press of the space bar ends a word and types
      one space, in the popup and in Settings.
- [ ] The bar is placed correctly on a second display and at different scale factors.
- [ ] Selecting text in a terminal does not interrupt a running command.
