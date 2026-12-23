# Як у v1 поводитися з App, які ідентифікатор не розрізняє: браузер, термінал, `explorer.exe`, UWP?

Type: grilling
Status: resolved
Blocked by: —

## Question

Ключ App — це `desktopFileName` / `resourceClass` на KDE ([KDE Plasma (Wayland): як дізнатися, який App зараз активний?](02-kde-active-app.md)) та ім'я exe плюс AUMID на Windows ([Windows 11: утримання клавіші, активний App, Overlay та автозапуск без прав адміна](04-windows-platform.md)). Зіставлення — точні ключі для кожної ОС ([Який формат і яка формально описана структура файлу Cheat sheet?](07-cheat-sheet-format.md)). Цього не вистачає там, де користувач вважає різними застосунками те, що для програми є одним App:

- **Вкладки браузера** (Gmail, Jira, Figma у Chrome / Firefox) і **програми в терміналі** (vim, tmux, htop у Konsole / Windows Terminal) відрізняються лише заголовком вікна (`caption` на KDE, заголовок вікна на Windows).
- **PWA з Chromium:** на KDE мають власний `app_id`. Як вони виглядають на Windows, ще не перевірено.
- **Windows:** робочий стіл, taskbar і Провідник — усе це `explorer.exe`. Класичні UWP-застосунки показуються під `ApplicationFrameHost.exe` (AUMID їх розрізняє).
- **Electron-застосунки:** зазвичай мають власне ім'я exe / `app_id`, тож проблеми немає, але це треба підтвердити.

Що вирішити для v1:
1. Чи додаємо в `match` тип ключа «заголовок вікна» (підрядок / регулярний вираз)? Якщо так, як він поєднується з ключем App: лише разом з ним чи окремо, і що перемагає при конфлікті з точним ключем.
2. Що Peek key показує над робочим столом / taskbar на Windows: Cheat sheet для `explorer.exe`, System cheat sheet чи щось інше.
3. Які з цих випадків свідомо лишаються обмеженням v1 (і тоді записуються в специфікацію як відомі обмеження), а які виносяться за межі мапи.

Якщо рішення змінює формат Cheat sheet, оновити ADR [0001](../../../docs/adr/0001-cheat-sheet-format.md).

## Answer

**`title` як уточнення до ключа App; робочий стіл, taskbar і оболонка Windows — стан «немає App»; App id показує й заголовок.**

```yaml
match:
  windows:
    exe: [chrome.exe, msedge.exe]
    title: [" - Gmail"]
  kde:
    desktop_file: [google-chrome, firefox]
    title: [" - Gmail"]
```

- **Заголовок вікна.** У `match.windows` і `match.kde` є необов'язкове поле `title`: список підрядків, порівнюються без урахування регістру, без regex. Воно діє лише разом із щонайменше одним ключем App тієї самої ОС. `title` без ключа App схема відхиляє. Cheat sheet підходить, якщо збігся будь-який ключ App **і** будь-який рядок `title`.
- **Пріоритет.** Cheat sheet з `title` конкретніша і перемагає Cheat sheet без нього; показується лише вона, без склеювання. Серед однаково конкретних діє чинне правило: перший шлях відносно `cheat-sheets/` за алфавітом. Коли змінюється заголовок, Overlay оновлюється одразу, як і при зміні активного вікна (на KDE — `captionChanged` у KWin script, на Windows — `EVENT_OBJECT_NAMECHANGE`).
- **Вебзастосунок у вкладці**, для якого є Cheat sheet з `title`, — окремий App з погляду користувача.
- **Програми в терміналі** (vim, tmux, htop) розпізнаються лише через `title` і лише якщо самі ставлять заголовок (`set title` у vim, `set-titles on` у tmux). Дерево процесів термінала у v1 не аналізується. У `cheat-sheet-format.md` — короткий розділ про те, як змусити термінал показувати назву програми.
- **Стан «немає App».** Програма сама, за вшитим у код списком, вважає станом «немає App»:
  - Windows: робочий стіл (`explorer.exe`, класи `Progman` / `WorkerW`), taskbar (`Shell_TrayWnd` / `Shell_SecondaryTrayWnd`), Start (`StartMenuExperienceHost.exe`), пошук (`SearchHost.exe`), центр сповіщень (`ShellExperienceHost.exe`);
  - KDE: `plasmashell` (робочий стіл і панель). KRunner (`org.kde.krunner`) — звичайний App.

  Peek key у цьому стані показує System cheat sheet без рядка App id. Нового типу ключа в `match` немає. Провідник (`CabinetWClass`) — звичайний App `explorer.exe`.
- **AUMID на Windows** береться з першого доступного джерела: 1) AUMID вікна (`SHGetPropertyStoreForWindow` → `PKEY_AppUserModel_ID`), на ньому тримаються PWA (`Chrome._crx_<обрізаний id>[.UserData.<профіль>]`); 2) AUMID процесу (`GetApplicationUserModelId`, пакетні застосунки); 3) для `ApplicationFrameHost.exe` — AUMID процесу дочірнього вікна `Windows.UI.Core.CoreWindow`; якщо його немає, App id лишається `ApplicationFrameHost.exe`. `match.windows.aumid` порівнюється точно, без урахування регістру.
- **App id** (термін додано в GLOSSARY) — усе, що програма знає про активне вікно: на Windows `exe · AUMID · заголовок`, на KDE `desktop_file · resource_class · заголовок`. Показується над System cheat sheet, коли Cheat sheet не знайдено.
- **Electron і WebView2** мають власне ім'я exe (`Code.exe`, `slack.exe`, `ms-teams.exe`), окремого рішення не потребують. PWA на KDE мають власний `app_id` і зіставляються через `desktop_file`.

**Відомі обмеження v1** (для `spec.md`):
- програми в терміналі, які не ставлять заголовок, не розрізняються;
- вебзастосунки без відмінного тексту в заголовку не розрізняються;
- UWP-застосунок згорнутий або щойно запускається — App id `ApplicationFrameHost.exe`;
- AUMID PWA з Chrome залежить від назви теки профілю: для кількох профілів чи машин — кілька рядків у `aumid`.

**До чекліста тікета реалізації для Windows:** AUMID PWA в Chrome і Edge (для Edge схема `MSEdge._crx_…` не перевірена), класи вікон робочого столу й taskbar, що стає foreground-вікном при відкритті Start і пошуку.

Факти про Windows зібрав субагент за вихідним кодом Chromium (`shell_util.cc`, `shell_integration_win.cc`, `browser_window_property_manager_win.cc`) і Microsoft Learn (`GetApplicationUserModelId`). ADR [0001](../../../docs/adr/0001-cheat-sheet-format.md) доповнено.
