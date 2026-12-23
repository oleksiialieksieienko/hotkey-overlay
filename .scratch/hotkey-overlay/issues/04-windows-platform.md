# Windows 11: утримання клавіші, активний App, Overlay та автозапуск без прав адміна

Type: research
Status: resolved
Blocked by: —

## Question

Як на Windows 11 без прав адміністратора реалізувати чотири речі, і які в кожної обмеження?

1. **Утримання Peek key**: `WH_KEYBOARD_LL` проти `RegisterHotKey` (у якого немає події відпускання) проти Raw Input. Чи можна «ковтати» клавішу, щоб App її не отримав. Обмеження UIPI щодо вікон, запущених від імені адміністратора (відоме і прийняте обмеження), поведінка на екрані блокування / UAC. Як на хуки клавіатури реагують Defender і SmartScreen.
2. **Активний App**: `GetForegroundWindow` → процес → ім'я exe. Що зі UWP / packaged-застосунками (`ApplicationFrameHost.exe`, AUMID). Чи можна відстежувати зміни (`SetWinEventHook` / `EVENT_SYSTEM_FOREGROUND`).
3. **Overlay**: layered window з `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`, per-pixel alpha (`UpdateLayeredWindow`) або DirectComposition. Чи видно Overlay над повноекранними застосунками. Як вибрати монітор активного вікна. Як поводитися з різним DPI на двох моніторах.
4. **Автозапуск і встановлення в профіль**: `HKCU\...\Run` проти папки Startup, розташування в `%LOCALAPPDATA%`, чи лякають SmartScreen непідписані exe.

Rust: що з цього покриває crate `windows` / `windows-sys`, які є готові приклади.

Тільки первинні джерела: Microsoft Learn, документація crate.

Findings: гілка `research/windows-platform`, файл `docs/research/windows-platform.md`.

## Answer

**Усі чотири речі можливі без прав адміна.** Деталі й джерела: гілка `research/windows-platform`, файл `docs/research/windows-platform.md` (коміт fd74ac2). Твердження без первинного джерела позначені «[не підтверджено]»; наприкінці файлу 8 відкритих питань для прототипу.

1. **Peek key**: `SetWindowsHookExW(WH_KEYBOARD_LL)`. Бачить і натискання, і відпускання, вміє «ковтати» клавішу, не потребує DLL і прав адміна. `RegisterHotKey` не повідомляє про відпускання. Raw Input не вміє ковтати. Так само зроблено в PowerToys. Межі: hook сліпий над вікнами, запущеними від адміна (прийнято). На lock screen і під час UAC відпускання можна пропустити, тому Overlay ховаємо за `WTS_SESSION_LOCK` і страхуємося таймером, який перевіряє стан клавіші. Обробник довше 1000 мс → hook мовчки знімається, тому hook на окремому потоці.
2. **Активний App**: `GetForegroundWindow` → PID → `QueryFullProcessImageNameW` → ім'я exe. Зміни ловимо через `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)`. Для пакетних застосунків додатково є AUMID. Класичні UWP-застосунки показуються під `ApplicationFrameHost.exe`, тож справжній застосунок доведеться шукати евристикою. Робочий стіл, taskbar і Провідник — усе `explorer.exe`.
3. **Overlay**: одне вікно, створене під час старту і приховане (`LAYERED | TRANSPARENT | NOACTIVATE | TOPMOST | TOOLWINDOW`). Вміст через `UpdateLayeredWindow` з premultiplied alpha, показ через `SW_SHOWNA`. Монітор беремо той, на якому активне вікно, з його DPI; процес оголошується Per-Monitor V2 у маніфесті. Над borderless і flip-model повноекранними застосунками Overlay видно; старий exclusive fullscreen — ризик без джерела.
4. **Автозапуск**: `HKCU\...\Run` (запасний — Startup-папка). exe лежить у `%LOCALAPPDATA%\Programs\...`.

Непідписаний exe показує попередження SmartScreen, і репутація скидається з кожною версією.

Rust: `windows-sys` 0.101 покриває майже все; crate `windows` потрібен для COM (Direct2D / DirectWrite для тексту).

Зразок для формату: PowerToys Shortcut Guide — утримання Win показує шпаргалку з YAML-файлів, App визначається за іменем процесу.
