# Hotkey Overlay

A text-only overlay that shows keyboard shortcuts for the app you are working in, visible only while a key is held. Terms are English; Ukrainian equivalents in parentheses.

## Language

**App** (застосунок):
The program you are currently working in, whose Cheat sheet the Overlay shows. The desktop, the taskbar or panel, and the Windows Start menu, search and notification centre are not an App.
_Avoid_: application window, program, tool

**App id** (ідентифікатор App):
What the Overlay knows about the active window and matches against Cheat sheets; shown above the System cheat sheet when no Cheat sheet fits.
_Avoid_: window class, process name

**Shortcut** (сполучення):
One key combination together with a short description of the action it triggers in an App or in the OS, and optionally a long description of one or two sentences.
_Avoid_: hotkey, keybinding, key combo

**Cheat sheet** (шпаргалка):
The set of Shortcuts for one App, kept in a hand-editable text file shared across operating systems.
_Avoid_: keymap, profile, config

**Section** (розділ):
A named group of Shortcuts within a Cheat sheet; the Overlay lays Sections out as columns, in file order.
_Avoid_: group, category

**System cheat sheet** (системна шпаргалка):
The Cheat sheet for the current operating system or desktop environment (Windows, KDE Plasma) rather than for an App.
_Avoid_: OS cheat sheet, global cheat sheet

**Peek key**:
The key you hold down to see the Cheat sheet of the current App; if toggling is allowed, a short tap shows the Overlay until the key is tapped again.
_Avoid_: hotkey, trigger key, activation key

**System peek key**:
The key you hold down (or tap, if toggling is allowed) to see the System cheat sheet.
_Avoid_: system hotkey

**Highlight** (підсвітка):
A personal mark on a Shortcut saying "this one interests me right now", which makes the Overlay emphasise it.
_Avoid_: favourite, pin, star

**Settings** (налаштування):
One person's own preferences: the Peek key and System peek key, whether toggling is allowed, and the overall look of the Overlay; kept apart from Cheat sheets, which are meant to be shared.
_Avoid_: config, preferences, profile

**Overlay**:
The borderless, backgroundless text drawn on top of the screen while a Peek key is held or toggled on.
_Avoid_: popup, window, HUD
