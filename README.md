# Hotkey Overlay

Shows the keyboard shortcuts of the app you are working in while you hold a key. Release the key and they are gone. The Overlay is plain text on top of the screen; the app keeps the focus.

- Hold the **Peek key** (ScrollLock): the Cheat sheet of the current App.
- Hold the **System peek key** (Pause on KDE Plasma, Shift+ScrollLock on Windows): the System cheat sheet, with the shortcuts of KDE Plasma or Windows itself. It also appears when the App has no Cheat sheet yet.

Cheat sheets are YAML files: [ask your AI agent](#ask-your-ai-agent) for one, or write it yourself. Only the System cheat sheets come with the program.

Hotkey Overlay runs on:

- KDE Plasma 6.8 or later on Wayland, with xdg-desktop-portal 1.21 or later: [install](#install-on-kde-plasma);
- Windows 11: [install](#install-on-windows).

## Install on KDE Plasma

In a terminal inside your Plasma session, on x86_64:

```sh
curl -fsSL https://github.com/oleksiialieksieienko/hotkey-overlay/releases/latest/download/install.sh | sh
```

[The script](install.sh) downloads the latest release to a temporary folder, checks it, runs its `install` command and removes the temporary folder. Root is not needed.

The first time, KDE Plasma asks about the two keys: accept ScrollLock and Pause, or set others. `install` then prints the keys that are bound, starts the program, and prints the command that shows its log. From now on the program starts with every session; to stop that, turn it off in System Settings → Autostart.

Now hold the System peek key to see the System cheat sheet.

`install` writes:

| Path | What |
|---|---|
| `~/.local/bin/hotkey-overlay` | the program |
| `~/.local/share/applications/io.github.oleksiialieksieienko.HotkeyOverlay.desktop` | the entry in the application menu |
| `~/.config/autostart/io.github.oleksiialieksieienko.HotkeyOverlay.desktop` | the start with the session |
| `~/.config/hotkey-overlay/` | the [configuration folder](#configuration-folder) |

### Update

Run the same command again. It replaces the running copy and keeps your keys, Settings and Cheat sheets.

It never changes files in `cheat-sheets/`, so a newer System cheat sheet does not arrive by itself. To take it, replacing your own changes to that file:

```sh
curl -fsSL -o ~/.config/hotkey-overlay/cheat-sheets/system-kde.yaml \
  https://raw.githubusercontent.com/oleksiialieksieienko/hotkey-overlay/main/cheat-sheets/system-kde.yaml
```

### Build it yourself

You need a recent stable [Rust](https://rustup.rs) toolchain. In the folder of this repository:

```sh
cargo build --release
target/release/hotkey-overlay install
```

### Other commands

If `~/.local/bin` is not in your `PATH`, write `~/.local/bin/hotkey-overlay` instead of `hotkey-overlay`.

- `hotkey-overlay quit` stops the program until the next session. To start it again sooner, open Hotkey Overlay from the application menu.
- `hotkey-overlay uninstall` stops the program and removes it, its menu entry and its autostart entry. Your keys and the configuration folder stay; delete `~/.config/hotkey-overlay` yourself if you do not need it.
- `hotkey-overlay check` checks Settings and all Cheat sheets, prints a line for each file with a problem and exits with 1 if there are any. The program does not have to be running.
- `hotkey-overlay apps` prints the App ids of the open Apps, ready for `match` in a Cheat sheet. With `--titles` it also prints the window titles; they can hold private text, such as mail subjects.
- `hotkey-overlay --version` shows the version and the git commit.

## Install on Windows

In PowerShell, on x86_64:

```powershell
irm https://github.com/oleksiialieksieienko/hotkey-overlay/releases/latest/download/install.ps1 | iex
```

[The script](install.ps1) downloads the latest release to a temporary folder, checks it, runs its `install` command and removes the temporary folder. Administrator rights are not needed.

The program starts at once and from now on every time you sign in. To stop that, turn it off in Settings → Apps → Startup. Now hold Shift+ScrollLock to see the System cheat sheet.

`install` writes:

| Path | What |
|---|---|
| `%LOCALAPPDATA%\Programs\HotkeyOverlay\hotkey-overlay.exe` | the program |
| `HotkeyOverlay` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` | the start when you sign in |
| `%APPDATA%\HotkeyOverlay\` | the [configuration folder](#configuration-folder) |

### Without the script

Download `hotkey-overlay-windows-x86_64.exe` from the [latest release](https://github.com/oleksiialieksieienko/hotkey-overlay/releases/latest) and run its `install` in a terminal in the folder with the file:

```bat
.\hotkey-overlay-windows-x86_64.exe install
```

The terminal may show its prompt before the output; that is normal. `install` removes the mark that Windows put on the downloaded file from the installed copy; otherwise Windows would ask for a confirmation at every start.

### If Windows blocks the program

The file is not signed, and it listens to the keyboard to notice the Peek key. Microsoft Defender has taken a build of it for a trojan (`Trojan:Win32/Bearfoos.B!ml`, a guess of its machine learning) and removed the installed copy. The script does not work around this. Later builds were not blocked. If it happens to you, see what was blocked in Windows Security → Virus & threat protection → Protection history, and please [open an issue](https://github.com/oleksiialieksieienko/hotkey-overlay/issues) with the version.

### If it does not start when you sign in

The policy of a company can turn off the `Run` key. Then make a shortcut in the Startup folder: press Win+R, enter `shell:startup`, and in the folder that opens choose New → Shortcut with this location:

```
%LOCALAPPDATA%\Programs\HotkeyOverlay\hotkey-overlay.exe
```

### Update and other commands on Windows

To update, run the same command as for the installation: it replaces the running copy and keeps your Settings and Cheat sheets. Files in `cheat-sheets\` are never changed, so a newer System cheat sheet does not arrive by itself; copy [system-windows.yaml](cheat-sheets/system-windows.yaml) there to take it.

The program is not in `PATH`. In Command Prompt:

```bat
"%LOCALAPPDATA%\Programs\HotkeyOverlay\hotkey-overlay.exe" quit
```

- `quit` stops the program until you sign in again. To start it sooner, run the same file without a command, for example with Win+R.
- `uninstall` stops the program and removes it and its start when you sign in. The configuration folder stays; delete it yourself if you do not need it.
- `check` and `--version` work as [on KDE Plasma](#other-commands). `apps` does not work on Windows yet: to see an App id, hold the Peek key in the App.

### Build it yourself for Windows

You build the program on Linux and copy one file to the Windows computer.

1. On Linux, install a recent stable [Rust](https://rustup.rs) toolchain and the MinGW-w64 compiler (`mingw-w64-gcc` on Arch Linux, `gcc-mingw-w64-x86-64` on Ubuntu 26.04 or later). With binutils older than 2.44 the program crashes at start; `x86_64-w64-mingw32-ld --version` shows the version. In the folder of this repository:

   ```sh
   rustup target add x86_64-pc-windows-gnu
   cargo build --release --target x86_64-pc-windows-gnu
   ```

2. Copy `target/x86_64-pc-windows-gnu/release/hotkey-overlay.exe` to the Windows computer.
3. There, in a terminal in the folder with the file:

   ```bat
   .\hotkey-overlay.exe install
   ```

## Keys

### On KDE Plasma

The keys belong to KDE Plasma, not to a file. To bind or change them, open **System Settings → Shortcuts → Hotkey Overlay** and set a key for:

- "Show the cheat sheet of the current app": the Peek key;
- "Show the system cheat sheet": the System peek key.

The running program picks up the new keys at once. This is also the way to bind them if you cancelled the dialog during `install`: KDE Plasma does not ask a second time.

### On Windows

The keys are in `settings.yaml` in the [configuration folder](#configuration-folder). For example, for a keyboard without ScrollLock:

```yaml
format: 1
windows:
  peek_key: F9
  system_peek_key: Shift+F9
```

The running program picks up the new keys at once. [settings-format.md](schema/settings-format.md) lists the keys you can use.

### Tap instead of hold

To show the Overlay with a tap instead of holding the key, set `allow_toggle: true` in [Settings](schema/settings-format.md).

## Ask your AI agent

For now, configuration is AI first. `install` puts a [skill](skill/SKILL.md) in the configuration folder that tells an agent how to write Cheat sheets and Settings. Start your agent there, for example Claude Code:

```sh
cd ~/.config/hotkey-overlay && claude
```

On Windows the folder is `%APPDATA%\HotkeyOverlay`.

Then ask for what you want:

> Make a cheat sheet for Dolphin. I mostly split the view and rename files.

The agent asks what matters to you, looks up the App's documentation and shows you a list of Shortcuts. It writes the file once you agree, and checks it with `hotkey-overlay check`.

The skill is in `.claude/skills/`, where Claude Code looks, and in `.agents/skills/`, where Codex and other agents do. It has not been tried with Codex yet.

You can always edit the files by hand instead, as described below.

## Configuration folder

Everything you write is in `~/.config/hotkey-overlay/` (or `$XDG_CONFIG_HOME/hotkey-overlay/`) on KDE Plasma and in `%APPDATA%\HotkeyOverlay\` on Windows:

```
settings.yaml     optional: font size, colours, tap to toggle
cheat-sheets/     your Cheat sheets, subfolders allowed
schema/           written by install: schemas and descriptions of both formats
.agents/skills/hotkey-overlay/   written by install: the skill for AI agents
.claude/skills/hotkey-overlay/   the same skill, for Claude Code
```

- How to write a Cheat sheet: [cheat-sheet-format.md](schema/cheat-sheet-format.md). To learn what to put in `match`, hold the Peek key in an App without a Cheat sheet: the Overlay shows its App id.
- What can be set in `settings.yaml`: [settings-format.md](schema/settings-format.md).

Changes are picked up as soon as you save. If a file has an error, the Overlay shows it at the top and goes on with the last valid version of that file. If there was none since the program started, it skips that Cheat sheet, or uses the default Settings. To see the problems of all files at once, run `hotkey-overlay check`.

The System cheat sheet lists the default keys of KDE Plasma or Windows. If you changed some of them, edit `cheat-sheets/system-kde.yaml` or `cheat-sheets/system-windows.yaml` to match, and put `highlight: true` on the Shortcuts you want to learn.

### Keep it in git or in the cloud

The path of the folder is fixed, but the folder can be a symbolic link on KDE Plasma and a junction on Windows. The same folder works on both.

On KDE Plasma, for example, to move it to `~/Sync/hotkey-overlay`, which must not exist yet:

```sh
hotkey-overlay quit
mv ~/.config/hotkey-overlay ~/Sync/hotkey-overlay
ln -s ~/Sync/hotkey-overlay ~/.config/hotkey-overlay
```

Then start Hotkey Overlay from the application menu.

On Windows, in Command Prompt (PowerShell has no `mklink`), to move it to `Sync\HotkeyOverlay` in your user folder, where `Sync` must exist and `HotkeyOverlay` must not:

```bat
"%LOCALAPPDATA%\Programs\HotkeyOverlay\hotkey-overlay.exe" quit
move "%APPDATA%\HotkeyOverlay" "%USERPROFILE%\Sync\HotkeyOverlay"
mklink /J "%APPDATA%\HotkeyOverlay" "%USERPROFILE%\Sync\HotkeyOverlay"
start "" "%LOCALAPPDATA%\Programs\HotkeyOverlay\hotkey-overlay.exe"
```

A junction needs no administrator rights, but leads only to a folder on a disk of this computer, not to a network share.

On another computer, make the link before the first `install`; if there is a configuration folder already, move it away first.

- Edits, `git pull` and cloud sync are picked up without a restart. After you point the link at another folder, start Hotkey Overlay again: the new copy replaces the running one.
- On Windows, a junction deeper than `cheat-sheets\` itself is read, but changes behind it are picked up only after a restart of the program.
- `install` rewrites `schema/` and the two `skills/hotkey-overlay/` folders, so in git those files change when you update the program. Other skills next to them stay as they are.

## Programs in a terminal

To Hotkey Overlay a terminal is one App, whatever runs in it. A Cheat sheet for a program in it, such as Vim, needs `title` in `match`, and works only if the name of the program is in the title of the window:

```yaml
match:
  kde:
    desktop_file: [org.kde.konsole, Alacritty]
    title: [vim]
  windows:
    exe: [WindowsTerminal.exe]
    title: [vim]
```

`title` matches any part of the window title, ignoring case, so a folder called `vim` matches as well.

How to get the name into the title:

- **Konsole** shows the name of the running program by default (`%d : %n`). To show the title that the program sets instead, as tmux needs, add `%w` in Settings → Edit Current Profile → Tabs → Tab title format.
- **Vim and Neovim**: `set title` in `~/.vimrc`, or `vim.opt.title = true` in `init.lua`.
- **tmux**: in `~/.tmux.conf`, the second line puts the name of the program in the active pane into the title:

  ```
  set -g set-titles on
  set -g set-titles-string "#{pane_current_command}"
  ```

- **Other programs**: have the shell set the title before it starts them and clear it afterwards. For Bash or Zsh, in `~/.bashrc` or `~/.zshrc`:

  ```sh
  htop() { printf '\e]0;htop\a'; command htop "$@"; printf '\e]0;\a'; }
  ```

To check, hold the Peek key in the terminal while it has no Cheat sheet: the title is the last part of the App id.

## Known limitations

- Programs in a terminal that do not set the window title cannot be told apart. Neither can web apps in a browser without a text of their own in the title.
- Characters that the Inter font does not have, such as `⌘` and emoji, are not shown.
- After a crash the program does not restart by itself: start it again.
- `keys` in a Cheat sheet is free text. The program neither checks it nor translates `Meta` to `Win`.

On KDE Plasma:

- The keys do not work while the focus is in a virtual machine, a remote desktop or an X11 app that has grabbed the keyboard.
- With two monitors the Overlay goes to the one without the active window. This has not been tried on real hardware yet.

On Windows:

- The keys do not work over the windows of programs that run as administrator, such as Task Manager.
- An app from the Microsoft Store that is minimized or has just started may have the App id `ApplicationFrameHost.exe`.
- The AUMID of a web app installed with Chrome depends on the Chrome profile. For several profiles or computers, list each one in `aumid`.

## If something is wrong

On KDE Plasma, the log is in the journal:

```sh
journalctl --user --unit 'app-io.github.oleksiialieksieienko.HotkeyOverlay@*'
```

On Windows, it is in `%LOCALAPPDATA%\HotkeyOverlay\log.txt`, and the one of the previous run in `log.old.txt` next to it.

## Development

- Work goes to `dev`. CI checks every push: formatting, Clippy, tests, the install scripts and the release builds for Linux and Windows.
- Try the Overlay by hand from a local build before a release: CI cannot.
- To release, raise `version` in `Cargo.toml` on `dev` and open a pull request from `dev` to `main`. Merge it with a merge commit: CI then tags the version and publishes it as a GitHub release.

## License

[MIT](LICENSE). The Inter font is under the [SIL Open Font License](crates/core/assets/fonts/Inter-LICENSE.txt).
