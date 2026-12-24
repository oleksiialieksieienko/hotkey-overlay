# 31: Активний App на Windows

Status: resolved
Blocked by: 30

## What to build

На Windows Overlay показує Cheat sheet активного App, як на KDE. Без Cheat sheet людина бачить «No cheat sheet for `exe · AUMID · заголовок`» над System cheat sheet. Робочий стіл, taskbar, Start, пошук і центр сповіщень — стан «немає App».

Рішення: [spec.md](../spec.md) розділи 2.2, 6, 7.2; [Windows-платформа](04-windows-platform.md); [Неоднозначні App](14-ambiguous-apps.md).

## Acceptance criteria

- [x] `SetWinEventHook` подієво повідомляє про зміну foreground-вікна, заголовка, руху й розміру; ядро отримує ключі App (`exe`, `aumid`), заголовок і геометрію.
- [x] AUMID визначається для звичайних застосунків, UWP і PWA.
- [x] Стан «немає App»: класи вікон робочого столу, taskbar, Start, пошуку й центру сповіщень. Провідник (`CabinetWClass`) — звичайний App.
- [x] Зіставлення з `match.windows` (`exe`, `aumid`, `title`) працює за тими самими правилами ядра, що на KDE.
- [x] Перевірено у VM й записано в `## Comments`: App id і AUMID звичайних застосунків, PWA в Chrome і Edge (зокрема схема `MSEdge._crx_…`), UWP під `ApplicationFrameHost.exe`, класи вікон, що стають foreground, коли відкриті Start і пошук.

## Comments

- Код готовий і перевірений у VM (24.12.2026). Правила зіставлення, App id і «немає App» перевіряють unit-тести ядра.
- Клас вікна входить у ключі App (`AppKeys::Windows`), але Cheat sheet його не бачить: він лише відрізняє робочий стіл і taskbar від Провідника.
- Заголовок і рух відстежуються лише для процесу активного вікна: глобальний hook будив би програму на кожен рух миші. Активне вікно перечитується ще й на кожне натискання, бо UWP-застосунок отримує внутрішнє вікно вже після того, як став активним.
- Для UWP `exe` — це процес самого застосунку, а `ApplicationFrameHost.exe` лишається, коли внутрішнього вікна немає.
- Wine для перевірки не годиться: у ньому немає `GetApplicationUserModelId` (програма падає на першому активному вікні), а hook за процесом не отримує подій. У Wine перевірено копію із заглушкою AUMID і глобальним hook: `exe`, клас, заголовок, рух і розмір доходять до ядра.

- `EVENT_SYSTEM_FOREGROUND` приходить на ~16 мс раніше, ніж `GetForegroundWindow` повертає нове вікно (так було з Edge). Тому активне вікно береться з самої події.

**Перевірено у VM** (Windows 11 26H2, збірка 26300, два монітори, масштаб 100 %, `--verbose`):

| Вікно | `exe` | AUMID | Клас |
|---|---|---|---|
| Notepad | `Notepad.exe` | `Microsoft.WindowsNotepad_8wekyb3d8bbwe!App` | `Notepad` |
| Windows Terminal | `WindowsTerminal.exe` | `Microsoft.WindowsTerminal_8wekyb3d8bbwe!App` | `CASCADIA_HOSTING_WINDOW_CLASS` |
| Edge | `msedge.exe` | `MSEdge` | `Chrome_WidgetWin_1` |
| Chrome | `chrome.exe` | `Chrome` | `Chrome_WidgetWin_1` |
| PWA в Chrome (squoosh.app) | `chrome.exe` | `Chrome._crx_fklnhlgfamaldenkmoeccpkmmf` | `Chrome_WidgetWin_1` |
| PWA в Edge (squoosh.app) | `msedge.exe` | `squoosh.app-A43AE89D_70njpbgqvkpmr!App` | `Chrome_WidgetWin_1` |
| Провідник | `explorer.exe` | — | `CabinetWClass` |
| Calculator (UWP) | `CalculatorApp.exe`, під час запуску `ApplicationFrameHost.exe` | `Microsoft.WindowsCalculator_8wekyb3d8bbwe!App` | `ApplicationFrameWindow` |
| Робочий стіл | `explorer.exe` | — | `Progman` |
| Taskbar (Win+T) | `explorer.exe` | — | `Shell_TrayWnd` |
| Start і пошук | `SearchHost.exe` | `MicrosoftWindows.Client.CBS_cw5n1h2txyewy!CortanaUI` | `Windows.UI.Core.CoreWindow` |
| Центр сповіщень | `ShellExperienceHost.exe` | `Microsoft.Windows.ShellExperienceHost_cw5n1h2txyewy!App` | `Windows.UI.Core.CoreWindow` |
| Швидкі налаштування (Win+A) | `ShellHost.exe` | — | `ControlCenterWindow` |

- Над оболонкою F9 показує System cheat sheet без App id. `ShellHost.exe` у рішеннях не було, його додано до списку «немає App».
- Зміна заголовка, відновлення й прикріплення вікна Edge доходять за подіями, без натискання клавіші. Перший кадр — 19–28 мс.
- Заголовок Edge містить невидимий U+200B: `Microsoft\u{200b} Edge`. Рядок `title` зі словами «Microsoft Edge» не збіжиться.
- `explorer.exe` на мить стає активним з класами `Static`, `ForegroundStaging`, `XamlExplorerHostIslandWindow` (Snap Assist). У Task View (Win+Tab) Overlay на другому моніторі не видно. Це не змінювалося.

- Edge реєструє PWA як пакетний застосунок, тож схеми `MSEdge._crx_…` немає. AUMID збігається з AppID у `Get-StartApps`. Діалоги Edge («Install app», «App installed») AUMID не мають.

- Тимчасова Cheat sheet з `aumid` обох PWA (в іншому регістрі) і `title` показалася над кожною з них.
- У VM лишилися Chrome і тестова PWA Squoosh в обох браузерах.
