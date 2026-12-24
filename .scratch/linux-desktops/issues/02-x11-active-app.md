# X11: як дізнатися активний App і його ідентифікатор?

Type: research
Status: claimed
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
