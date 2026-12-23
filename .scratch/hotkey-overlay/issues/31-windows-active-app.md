# 31: Активний App на Windows

Status: ready-for-agent
Blocked by: 30

## What to build

На Windows Overlay показує Cheat sheet активного App, як на KDE. Без Cheat sheet людина бачить «No cheat sheet for `exe · AUMID · заголовок`» над System cheat sheet. Робочий стіл, taskbar, Start, пошук і центр сповіщень — стан «немає App».

Рішення: [spec.md](../spec.md) розділи 2.2, 6, 7.2; [Windows-платформа](04-windows-platform.md); [Неоднозначні App](14-ambiguous-apps.md).

## Acceptance criteria

- [ ] `SetWinEventHook` подієво повідомляє про зміну foreground-вікна, заголовка, руху й розміру; ядро отримує ключі App (`exe`, `aumid`), заголовок і геометрію.
- [ ] AUMID визначається для звичайних застосунків, UWP і PWA.
- [ ] Стан «немає App»: класи вікон робочого столу, taskbar, Start, пошуку й центру сповіщень. Провідник (`CabinetWClass`) — звичайний App.
- [ ] Зіставлення з `match.windows` (`exe`, `aumid`, `title`) працює за тими самими правилами ядра, що на KDE.
- [ ] Перевірено у VM й записано в `## Comments`: App id і AUMID звичайних застосунків, PWA в Chrome і Edge (зокрема схема `MSEdge._crx_…`), UWP під `ApplicationFrameHost.exe`, класи вікон, що стають foreground, коли відкриті Start і пошук.
