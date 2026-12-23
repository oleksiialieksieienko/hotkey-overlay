# Settings format

Settings hold one person's own preferences: the look of the Overlay, whether a tap of a Peek key keeps it shown, and the Peek key and the System peek key on Windows. Cheat sheets are meant to be shared; Settings are not. This document and [`settings.schema.json`](settings.schema.json) next to it describe the file completely. The schema is the formal definition; this document explains it.

## File

- One optional YAML file, `settings.yaml`, in the configuration folder: `~/.config/hotkey-overlay/settings.yaml` on KDE Plasma, `%APPDATA%\HotkeyOverlay\settings.yaml` on Windows. The same file works on both.
- Without the file, or with an empty one, the program uses the defaults below. Write only the fields you want to change.
- The program picks up a change as soon as the file is saved, without a restart.
- A file is checked as a whole. If anything in it is wrong, the program keeps using the last valid version it has read since it started, or the defaults for every field if there was none, and the Overlay shows the first problem at the top as `settings.yaml:line:column — message`. The log has the problem with an excerpt of the file around it.
- `hotkey-overlay check` checks the file as it is now, together with all Cheat sheets, prints the problems in the same form and exits with 1 if there are any. It does not need the program to be running.
- Unknown fields are errors, so a typo such as `colour` is reported instead of ignored.

To get completion and checking in an editor with the YAML language server, start the file with:

```
# yaml-language-server: $schema=schema/settings.schema.json
```

## Full example

Every field with its default value, except `format`, which is required as soon as the file has any field:

```yaml
# yaml-language-server: $schema=schema/settings.schema.json
format: 1
allow_toggle: false
min_side_percent: 33
font_size: 17
colors:
  normal: "#ffffff"
  highlight: "#ffd23f"
  outline: "#000000"
windows:
  peek_key: ScrollLock
  system_peek_key: Shift+ScrollLock
```

A file that only makes the text larger and yellow less bright:

```yaml
format: 1
font_size: 22
colors:
  highlight: "#e0c060"
```

## Fields

| Field | Default | Meaning |
|---|---|---|
| `format` | — | Always `1`. Required when the file has any other field. |
| `allow_toggle` | `false` | `true` lets a short tap of the Peek key or the System peek key keep the Overlay shown until the next tap. Holding the key works either way. |
| `min_side_percent` | `33` | On a single monitor the Overlay goes into the free strip beside the active window when that strip is at least this wide, in percent of the screen width; otherwise it covers the whole screen. A whole number from `0` (beside the window whenever there is any room) to `100` (always over the whole screen). |
| `font_size` | `17` | The base font size in logical pixels, a whole number from `10` to `48`. Highlights are twice as large, Section names a bit smaller. It is multiplied by the scale of the monitor. |
| `colors` | | Colours of the Overlay; see below. |
| `windows` | | The Peek key and the System peek key on Windows; see below. |

### `colors`

The same as `colors` in a Cheat sheet: each of `normal` (ordinary Shortcuts, default white `"#ffffff"`), `highlight` (Highlights and error lines, default `"#ffd23f"`) and `outline` (the outline and the shadow around the text, default black `"#000000"`) is optional and written as `"#rrggbb"`. Quote the value: in YAML an unquoted `#` starts a comment.

Each colour comes from the first place that gives it, in this order:

1. `colors` in the Cheat sheet being shown;
2. `colors` in Settings;
3. the default above.

### `windows`

| Field | Default | Meaning |
|---|---|---|
| `peek_key` | `ScrollLock` | Shows the Cheat sheet of the active App. |
| `system_peek_key` | `Shift+ScrollLock` | Shows the System cheat sheet. |

Unlike `keys` in a Cheat sheet, these are read by the program, so they follow strict rules:

- Zero or more modifiers, then exactly one key, joined by `+` without spaces: `ScrollLock`, `Shift+ScrollLock`, `Ctrl+Alt+F12`.
- Modifiers are `Ctrl`, `Alt`, `Shift` and `Win`, each at most once and in this order: `Ctrl+Shift+F12`, not `Shift+Ctrl+F12`.
- The key is one of: letters `A` to `Z`, digits `0` to `9`, `F1` to `F24`, `Esc`, `Tab`, `Space`, `Enter`, `Backspace`, `Insert`, `Delete`, `Home`, `End`, `PgUp`, `PgDn`, `Up`, `Down`, `Left`, `Right`, `PrintScreen`, `ScrollLock`, `Pause`, `CapsLock`, `NumLock`.
- Names are case-sensitive, written as in this list.
- A combination of modifiers only, such as `Ctrl+Shift`, is an error, and so is the same combination for both keys.

The modifiers held when the key goes down must be exactly the ones written: with the defaults, `ScrollLock` with Shift held is only the System peek key, and `ScrollLock` with Ctrl held does nothing and goes to the App.

### No keys for KDE Plasma

There is no `kde:` block, and the schema does not allow one. On KDE Plasma the keys belong to the system: the first `hotkey-overlay install` suggests `ScrollLock` (Peek key) and `Pause` (System peek key), KDE Plasma asks about them in a dialog where you can set other keys, and from then on it remembers the answer. A field in this file could only suggest the key for that first time and would be wrong after any change, so there is none.

To change the keys on KDE Plasma, open System Settings → Shortcuts → Hotkey Overlay and assign other keys to "Show the cheat sheet of the current app" (the Peek key) and "Show the system cheat sheet" (the System peek key). The running program picks up the new keys at once. This file is not involved.
