# KDE Plasma (Wayland): як дізнатися, який App зараз активний?

Type: research
Status: resolved
Blocked by: —

## Question

Як програма користувача на KDE Plasma 6 (Wayland) може дізнатися, яке вікно зараз активне, і отримати для нього стабільний ідентифікатор App?

З'ясувати:
- Які механізми є без root: KWin scripting плюс D-Bus, `org.kde.KWin` D-Bus API, plasma-window-management protocol, інші.
- Які ідентифікатори доступні (`resourceClass`, `resourceName`, `desktopFileName`, заголовок вікна, PID → шлях до exe) і наскільки вони стабільні: Flatpak, Electron-застосунки, XWayland-вікна, термінали.
- Як дізнатися активне вікно в момент натискання Peek key: запитом чи підпискою на зміни. Яка затримка.
- Що з веб-застосунками в браузері та PWA: чи їх узагалі можна відрізнити.
- Rust: як це викликати (zbus тощо).

Тільки первинні джерела: код і документація KWin, документація KDE Developer.

Findings: гілка `research/kde-active-app`, файл `docs/research/kde-active-app.md`.

## Answer

**KWin script, який програма сама завантажує через D-Bus, плюс підписка на зміну активного вікна.** Деталі й джерела: гілка `research/kde-active-app`, файл `docs/research/kde-active-app.md` (коміт 3715191). Перевірено на KWin 6.8.4.

- Механізм: `org.kde.KWin /Scripting` → `loadScript(path, name)` + `run()`. Root і встановлення не потрібні. Скрипт підписується на `workspace.windowActivated` і `captionChanged` і через `callDBus` передає в наш D-Bus-сервіс `desktopFileName`, `resourceClass`, `resourceName`, `caption`, `pid`. Так роблять xremap (Rust, zbus) і kdotool.
- Програма тримає останнє значення в кеші й на Peek key реагує без затримки. Разовий запит займає ~1 мс (перший 6 мс), тож годиться як запасний.
- Ключ App: основний — `desktopFileName` (Wayland `app_id`), запасний — `resourceClass`. `resourceName` — ім'я exe, найближче до ключа на Windows, але ненадійний: для XWayland там instance з `WM_CLASS`, а Obsidian на системному Electron повертає `electron`. **Тому Cheat sheet має дозволяти кілька ключів для кожної ОС.**
- Flatpak: `app_id` = Flatpak ID. Він стабільний, але не такий, як у пакета з дистрибутива.
- PWA з Chromium мають власний `app_id` (`chrome-<id>-<profile>`), тож їх можна відрізнити. Вебзастосунки у звичайних вкладках розрізняються лише за заголовком. У терміналах видно тільки сам термінал.
- Overlay ніколи не повинен ставати активним вікном, інакше KWin повідомить активним App саме його.
- `queryWindowInfo()` інтерактивний: для автоматики не годиться, але дає користувачу спосіб дізнатися ідентифікатор вікна. Протокол `org_kde_plasma_window_management` технічно доступний, але KDE не дозволяє ним користуватися звичайним клієнтам, тому він лише резерв.
- Відкрито: що лежить у `resourceName` у Flatpak-застосунків; ідентифікатори XWayland-застосунків (Blender, JetBrains, Steam); чи стабільний формат заголовка Konsole.
