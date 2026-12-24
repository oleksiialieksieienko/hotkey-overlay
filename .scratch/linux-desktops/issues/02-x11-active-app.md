# X11: як дізнатися активний App і його ідентифікатор?

Type: research
Status: resolved
Blocked by: —

## Question

Як на X11 отримувати подією (без опитування) активне вікно, його App id, заголовок і геометрію, і наскільки це однаково на різних десктопах?

З'ясувати:
- `_NET_ACTIVE_WINDOW`, `_NET_CLIENT_LIST`, `WM_CLASS`, `_NET_WM_NAME`, `_NET_WM_PID`, `_GTK_APPLICATION_ID`, `_KDE_NET_WM_DESKTOP_FILE`, `_BAMF_DESKTOP_FILE`, `_NET_FRAME_EXTENTS`, `_GTK_FRAME_EXTENTS`: що є насправді й хто це встановлює.
- Чи можна надійно отримати назву desktop file, як на KDE (`match.kde.desktop_file`), чи лише `WM_CLASS`. Як Cinnamon сам зіставляє вікно із застосунком (`StartupWMClass`, WindowTracker). Flatpak, Snap, Electron, PWA в Chrome/Firefox, Wine і Steam.
- Чи збігається `WM_CLASS` на X11 з `resourceClass`, який KWin дає для тих самих App на Wayland: від цього залежить, чи підійдуть готові Cheat sheet з блоком `kde`.
- «Немає App»: робочий стіл (`nemo-desktop`), панелі, меню, `rofi` / `dmenu`, діалоги, вікна без `WM_CLASS`; відмінності на Xfce, MATE, i3.
- Гонки: вікно зникло між подією і читанням властивостей, `BadWindow`.
- Список відкритих App для команди `apps`.

Findings: гілка `research/x11-active-app`, файл `docs/research/x11-active-app.md`.

## Answer

**Так, подіями й майже однаково на всіх X11-десктопах. App id на X11 — `desktop_file · wm_class · title`, а готові блоки `match.kde` зможуть працювати й тут.** Деталі, джерела й таблиця App: гілка `research/x11-active-app`, файл `docs/research/x11-active-app.md` (коміт 6246930). VS Code, Obsidian, GNOME Terminal і робочий стіл перевірено наживо на Cinnamon 6.6; решта — за кодом.

- **Активне вікно:** `PropertyNotify` на кореневому вікні для `_NET_ACTIVE_WINDOW`. Muffin, xfwm4, marco та i3 поводяться однаково; xfwm4 пише два значення, беремо перше. Зміни заголовка, геометрії й `WM_CLASS` відстежуємо на самому вікні.
- **`desktop_file`** жодна властивість надійно не дає, його обчислюємо, і він може бути порожнім. Порядок, перший наявний файл: `_KDE_NET_WM_DESKTOP_FILE`, `_GTK_APPLICATION_ID`, назва файлу = instance або class з `WM_CLASS`, `StartupWMClass`, id з `.flatpak-info`.
- **`match.kde` підходить на X11**, якщо порівнювати його значення з набором {`desktop_file`, class, instance} без урахування регістру. Порівняння лише `resource_class` з `WM_CLASS` не досить: на Wayland KWin бере обидва ключі з `app_id`. Збіг за `desktop_file` має бути сильнішим за збіг за `WM_CLASS`, інакше PWA в Chrome 159 підійде й до Cheat sheet самого Chrome.
- **PID** беремо через X-Resource, не з `_NET_WM_PID`: у Flatpak там PID усередині пісочниці (в Obsidian — 2).
- **«Немає App»:** `_NET_ACTIVE_WINDOW` порожня або тип вікна `DESKTOP` чи `DOCK`; список назв програм не потрібен. Поки відкрито меню Cinnamon, `rofi` чи `dmenu`, активним, за кодом, лишається попередній App.
- **Геометрія:** координати відносно кореневого вікна плюс `_NET_FRAME_EXTENTS` або мінус `_GTK_FRAME_EXTENTS`, поділені на масштаб.
- **Гонки:** `BadWindow` означає, що вікна вже немає: чекаємо наступної події.
- **Команда `apps`:** `_NET_CLIENT_LIST` без вікон `DESKTOP`, `DOCK` і вікон без ключів.
- **App id змінюється з оновленнями.** Нові версії Electron ставлять у `WM_CLASS` назву desktop file. VS Code 1.151.1 тепер `com.microsoft.VSCode`, тож приклад у `schema/cheat-sheet-format.md` (`code`, `com.visualstudio.code`, `Code`) до нього не підходить; за кодом, на KDE так само.
- Не перевірено: Snap, клієнт Steam, справжні `WM_CLASS` Firefox, Chrome і PWA.
