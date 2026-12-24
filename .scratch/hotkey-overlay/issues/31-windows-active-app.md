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
- [x] Зіставлення з `match.windows` (`exe`, `aumid`, `title`) працює за тими самими правилами ядра, що на KDE.
- [ ] Перевірено у VM й записано в `## Comments`: App id і AUMID звичайних застосунків, PWA в Chrome і Edge (зокрема схема `MSEdge._crx_…`), UWP під `ApplicationFrameHost.exe`, класи вікон, що стають foreground, коли відкриті Start і пошук.

## Comments

- Код готовий (24.12.2026), у VM ще не перевірено, тож тікет відкритий. Правила зіставлення, App id і «немає App» перевіряють unit-тести ядра.
- Клас вікна входить у ключі App (`AppKeys::Windows`), але Cheat sheet його не бачить: він лише відрізняє робочий стіл і taskbar від Провідника.
- Заголовок і рух відстежуються лише для процесу активного вікна: глобальний hook будив би програму на кожен рух миші. Активне вікно перечитується ще й на кожне натискання, бо UWP-застосунок отримує внутрішнє вікно вже після того, як став активним.
- Для UWP `exe` — це процес самого застосунку, а `ApplicationFrameHost.exe` лишається, коли внутрішнього вікна немає.
- Wine для перевірки не годиться: у ньому немає `GetApplicationUserModelId` (програма падає на першому активному вікні), а hook за процесом не отримує подій. У Wine перевірено копію із заглушкою AUMID і глобальним hook: `exe`, клас, заголовок, рух і розмір доходять до ядра.

**Перевірити у VM**: запустити `Z:\release\hotkey-overlay.exe --verbose`; кожне активне вікно пишеться в `%LOCALAPPDATA%\HotkeyOverlay\log.txt` рядком `Active window` з `exe`, `aumid` і `window_class`.

1. Звичайний застосунок: зміна заголовка, рух і розмір вікна дають нові рядки (це перевіряє hook за процесом).
2. UWP (Settings, Calculator), PWA в Chrome і Edge.
3. Робочий стіл, taskbar, Start, пошук, центр сповіщень: над кожним F9 показує System cheat sheet без App id. Якщо `exe` чи клас інший, доповнити списки в `crates/core/src/lib.rs`.
4. Провідник: F9 показує його App id.
