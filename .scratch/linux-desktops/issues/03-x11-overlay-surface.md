# X11: як показати прозорий, «прохідний» для миші текст поверх усього без фокусу?

Type: research
Status: claimed
Blocked by: —

## Question

Як показати RGBA-буфер ядра на X11 так, щоб він був поверх усього, пропускав мишу, не брав фокус і з'являвся за ≤ 100 мс?

З'ясувати:
- `override_redirect` проти керованого вікна з `_NET_WM_WINDOW_TYPE_*` і `_NET_WM_STATE_ABOVE`: порядок поверх повноекранних вікон, панелей, меню; анімації Muffin; alt-tab, список вікон, скриншоти.
- 32-бітний ARGB visual, premultiplied alpha, `_NET_WM_CM_Sn`; передача буфера (`PutImage`, MIT-SHM), пам'ять у межах бюджету.
- Порожній input region через SHAPE / XFIXES.
- Повноекранні App: unredirect у Muffin та інших композиторах (`_NET_WM_BYPASS_COMPOSITOR`), відео, ігри.
- **Без композитора** (i3, вимкнений композитинг у Xfce й MATE): що видно замість прозорості; чи можна обійтися SHAPE bounding region за формою тексту з обведенням.
- Монітори й масштаб: RandR, робоча область (`_NET_WORKAREA`, `_GTK_WORKAREAS`), звідки взяти масштаб (`Xft.dpi`, `GDK_SCALE`, XSETTINGS), дробове масштабування Cinnamon.
- Блокування екрана: як дізнатися про нього на Cinnamon 6.6 і 6.8 (D-Bus `org.cinnamon.ScreenSaver`), на Xfce, MATE і через `logind`; чи видно Overlay поверх екрана блокування.
- Rust: `x11rb` без системних бібліотек.

Findings: гілка `research/x11-overlay-surface`, файл `docs/research/x11-overlay-surface.md`.
