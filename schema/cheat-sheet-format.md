# Cheat sheet format

A Cheat sheet lists the Shortcuts of one App. Hotkey Overlay shows it while the Peek key is held and that App is active. A System cheat sheet lists the Shortcuts of the operating system instead (see [System cheat sheet](#system-cheat-sheet)). This document and [`cheat-sheet.schema.json`](cheat-sheet.schema.json) next to it describe the file completely. The schema is the formal definition; this document explains it.

## Files

- One Cheat sheet per file, YAML, extension `.yaml`.
- Files live in `cheat-sheets/` in the configuration folder: `~/.config/hotkey-overlay/cheat-sheets/` on KDE Plasma, `%APPDATA%\HotkeyOverlay\cheat-sheets\` on Windows. Subfolders are read too, except folders whose name starts with a dot (such as `.git`).
- The file name is free and does not affect matching.
- A file is checked as a whole. If anything in it is wrong, the program keeps using the last valid version of the file it has read since it started, or skips the file if there was none. Checking stops at the first problem in a file. While files have problems, the Overlay shows the first of them at the top as `path:line:column — message (+N more errors)`, where N counts the problems in the other files. The log has each problem with an excerpt of the file around it.
- `hotkey-overlay check` prints the problem of every file, one per line as `path:line:column — message` (without `:line:column` when there is no single place, as for a conflict), and exits with 1 if there are any. It looks at the files as they are now, not at the last valid versions, and does not need the program to be running.
- Unknown fields are errors, so a typo such as `colour` is reported instead of ignored.

To get completion and checking in an editor with the YAML language server, start the file with:

```
# yaml-language-server: $schema=../schema/cheat-sheet.schema.json
```

(The path is relative to the Cheat sheet file; add `../` for each subfolder.)

## Full example

```yaml
# yaml-language-server: $schema=../schema/cheat-sheet.schema.json
format: 1
name: Visual Studio Code
match:
  windows:
    exe: [Code.exe]
  kde:
    desktop_file: [code, com.visualstudio.code]
    resource_class: [Code]
colors:
  highlight: "#ffd23f"
sections:
  - name: General
    shortcuts:
      - keys: Ctrl+Shift+P
        title: Command palette
        description: Run any command by name.
        highlight: true
      - keys: Ctrl+P
        title: Go to file
  - name: Editing
    shortcuts:
      - keys:
          windows: Shift+Alt+F
          kde: Ctrl+Shift+I
        title: Format document
      - keys: Ctrl+K Ctrl+C
        title: Comment lines
      - keys: Alt+LeftClick
        title: Add cursor
```

## Fields

### Top level

| Field | Required | Meaning |
|---|---|---|
| `format` | yes | Always `1`. |
| `name` | yes | Name of the App, for example `Visual Studio Code`. |
| `match` | one of `match`, `system` | Which Apps this Cheat sheet is for. |
| `system` | one of `match`, `system` | `windows` or `kde`: makes the file the System cheat sheet of that operating system. |
| `colors` | no | Colours of the Overlay while this App is active. |
| `sections` | yes | List of Sections. |

### `match`

`match` has a block per operating system, `windows` and `kde`; either may be left out. Each key is a list, because one App can have several names (a Flatpak id and a distribution package, for example).

| Field | Meaning |
|---|---|
| `windows.exe` | File name of the executable, for example `Code.exe`. |
| `windows.aumid` | AppUserModelID of a packaged app or a PWA. |
| `windows.title` | Parts of the window title. |
| `kde.desktop_file` | Desktop file name without `.desktop`, as KWin reports it in `desktopFileName`, for example `org.kde.dolphin`. |
| `kde.resource_class` | Window class, as KWin reports it in `resourceClass`. |
| `kde.title` | Parts of the window title. |

The Cheat sheet fits an App when any key of the current operating system is equal to the App's, ignoring case. There are no wildcards and no regular expressions. To see the keys of an App, hold the Peek key while it is active and no Cheat sheet fits: the Overlay shows its App id, `desktop_file · resource_class · title` on KDE Plasma and `exe · AUMID · title` on Windows.

`title` narrows a key down: the Cheat sheet then fits only when a key matches **and** the window title contains one of the listed parts, ignoring case. `title` works only together with a key of the same operating system, and a Cheat sheet with `title` wins over one without it. This is how a web app in a browser or a program in a terminal gets its own Cheat sheet:

```yaml
format: 1
name: Gmail
match:
  windows:
    exe: [chrome.exe, msedge.exe]
    title: [" - Gmail"]
  kde:
    desktop_file: [google-chrome, firefox]
    title: [" - Gmail"]
sections:
  - name: Mail
    shortcuts:
      - keys: C
        title: Compose
```

A terminal shows the name of the program only if the program sets the window title: `set title` in Vim, `set -g set-titles on` in tmux. A part of the title cannot be empty.

### When several Cheat sheets fit

- A Cheat sheet with `title` wins over one without it, wherever their files are.
- Among Cheat sheets that fit equally well, the first by path relative to `cheat-sheets/` wins, comparing paths with `/` between folders and ignoring case. The others are ignored for this App: the log warns about each, and the Overlay shows a line such as `cheat-sheets/b.yaml — ignored: cheat-sheets/a.yaml is for the same app` at the top. `hotkey-overlay check` reports the conflicts that need no window to be seen, for both operating systems: two Cheat sheets with the same key, both without `title` or with the same part in it.
- When no Cheat sheet fits, the Overlay shows `No cheat sheet for <App id>` and the System cheat sheet below it.

## System cheat sheet

A file with `system: kde` or `system: windows` instead of `match` is the System cheat sheet of that operating system. The Overlay shows it while the System peek key is held, while no App is active (the desktop and the panel, `plasmashell`, on KDE Plasma; the desktop, the taskbar, Start, search and the notification centre on Windows), and under the App id of an App without a Cheat sheet.

```yaml
# yaml-language-server: $schema=../schema/cheat-sheet.schema.json
format: 1
name: KDE Plasma
system: kde
sections:
  - name: Windows
    shortcuts:
      - keys: Meta+PgUp
        title: Maximize
```

- A file has either `match` or `system`, never both.
- Its `keys` are plain strings: a System cheat sheet belongs to one operating system already.
- The System cheat sheet for the other operating system is not used, so the same `cheat-sheets/` folder works on both machines.
- Of two System cheat sheets for one operating system, the first by path wins, as above, and the Overlay shows a line about the other one.
- Without a valid System cheat sheet for the current operating system, the Overlay shows `No system cheat sheet for KDE` (or `Windows`) at the top. The program does not fall back to a built-in one.

### `colors`

Each of `normal` (ordinary Shortcuts, default white `"#ffffff"`), `highlight` (Highlights and error lines, default `"#ffd23f"`) and `outline` (the outline and the shadow around the text, default black `"#000000"`) is optional and written as `"#rrggbb"`; a colour left out keeps the one from `colors` in Settings, or the default (see [`settings-format.md`](settings-format.md)). Quote the value: in YAML an unquoted `#` starts a comment.

### Sections

| Field | Required | Meaning |
|---|---|---|
| `name` | yes | Name of the Section, for example `Editing`. |
| `shortcuts` | yes | List of Shortcuts. |

The Overlay keeps the order of Sections and of the Shortcuts in them.

### Shortcuts

| Field | Required | Meaning |
|---|---|---|
| `keys` | yes | The key combination, shown exactly as written. |
| `title` | yes | Short description of the action, a few words. |
| `description` | no | Long description of one or two sentences, shown for Highlights. |
| `highlight` | no | `true` marks the Shortcut as interesting right now: the Overlay shows it larger, at the top. Without any Highlight the first Shortcuts take that place. |

When the key combination differs between operating systems, `keys` is a map instead of a string:

```
keys:
  windows: Shift+Alt+F
  kde: Ctrl+Shift+I
```

A Shortcut without a value for the current operating system is not shown there. A System cheat sheet always uses a plain string.

There is one key combination per Shortcut. Write alternatives as separate Shortcuts.

## Writing keys

`keys` is free text: the program shows it as written and does not check it. Use this notation so that all Cheat sheets look alike:

- `+` between keys pressed together: `Ctrl+Shift+P`.
- Modifiers first, in the order `Ctrl+Alt+Shift+Win` on Windows and `Ctrl+Alt+Shift+Meta` on KDE Plasma.
- Key names as printed on the key, starting with a capital: `Enter`, `Esc`, `Tab`, `Space`, `Backspace`, `Delete`, `Home`, `End`, `PgUp`, `PgDn`, `Up`, `Down`, `Left`, `Right`, `F1`, letters in upper case (`Ctrl+S`).
- A chord, keys pressed one after another, is separated by a space: `Ctrl+K Ctrl+S`.
- Mouse actions in words: `LeftClick`, `RightClick`, `MiddleClick`, `DoubleClick`, `Wheel`, `LeftDrag`, `MiddleDrag`, combined with modifiers as keys are: `Shift+MiddleDrag`.
- Only characters of the Inter font are shown; symbols such as `⌘` and emoji are not.
