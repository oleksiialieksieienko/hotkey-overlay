---
name: hotkey-overlay
description: Configures Hotkey Overlay, the program that shows an app's keyboard shortcuts while a key is held. Use when the user wants a cheat sheet for an app, a change to an existing cheat sheet or its highlights, a change to settings.yaml (font size, colours, tap to toggle) or other peek keys, or when the overlay shows an error or the wrong cheat sheet.
---

# Hotkey Overlay

The configuration folder is three levels above this file; all paths here start from it. If `hotkey-overlay` is not in `PATH`, run `~/.local/bin/hotkey-overlay` on Linux and `%LOCALAPPDATA%\Programs\HotkeyOverlay\hotkey-overlay.exe` on Windows.

Talk to the user in their language.

## New Cheat sheet

1. **Interview.** Ask, in one message:
   - which App it is for;
   - which actions matter most to them;
   - whether they changed any of its shortcuts;
   - which language to write the titles in.

   Skip what they have already told you. Done when you can answer all four.

2. **Find the sources.** Search the web for the App's shortcut documentation, the official one first, for the operating system the user is on. If they changed shortcuts, ask to read the App's own keybindings file; what it says wins over the documentation. Every Shortcut you propose must be **sourced**: read by you in the documentation or in that file, not recalled. If you cannot reach the web, say so and ask for a link or a file. Done when each action the user named is either sourced or on a list of what you could not find.

3. **Propose in the chat.** Show the Shortcuts grouped by Section, the few you would make a Highlight, links to the sources, and what you could not find. Choose what serves the actions the user named: this is a page to glance at, not the full reference. Then ask what to change.

4. **Agree.** Revise until the user says yes to the list. The file comes only after that yes.

5. **Get the App id.** Run `hotkey-overlay apps`; if the App is not listed, ask the user to open it and run it again. If that does not work, ask the user to hold the Peek key in the App: without a Cheat sheet, the Overlay shows the App id.

   A web app or a program in a terminal shares its App id with others and also needs `title`. Window titles can be private, so ask before you run `hotkey-overlay apps --titles`, or ask the user to tell you the title.

6. **Write the file.** Read `schema/cheat-sheet-format.md`, then write the agreed list to `cheat-sheets/<app>.yaml`. If a Cheat sheet already matches this App, edit that one. Fill in `match` and `keys` for the current operating system. Add another one only if the user asks, and tell them that its App id is a guess you cannot check.

7. **Check.** Run `hotkey-overlay check` and fix what it reports about your file. Done when it exits with 0, or when the only problems left are in files you did not touch; tell the user about those.

8. **Hand over.** Ask the user to hold the Peek key in the App and tell you whether it looks right. The running program has already picked up the file.

## Change a Cheat sheet

Read the file and `schema/cheat-sheet-format.md`. Show the change in the chat and get a yes, then write it and check it as in step 7. A Shortcut you add or correct must be sourced, as in step 2. The user may have edited the file by hand: keep everything the change does not concern, comments included.

## Change Settings

Read `schema/settings-format.md`. If the request names the exact change, make it; otherwise propose values first. Edit `settings.yaml`, creating it if it is not there, and check it as in step 7.

On KDE Plasma the Peek key and the System peek key are not in any file. Send the user to System Settings → Shortcuts → Hotkey Overlay.

## Something is wrong

Run `hotkey-overlay check` first. If it finds nothing and the Overlay still shows no Cheat sheet, compare `match` with `hotkey-overlay apps`.

`schema/` and this skill belong to the program: each `hotkey-overlay install` overwrites them.
