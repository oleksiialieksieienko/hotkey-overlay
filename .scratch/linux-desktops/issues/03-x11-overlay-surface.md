# X11: як показати прозорий, «прохідний» для миші текст поверх усього без фокусу?

Type: research
Status: resolved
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

## Answer

**Так: одне вікно `override_redirect` з 32-бітним ARGB visual, створене на старті й приховане.** Деталі й джерела: гілка `research/x11-overlay-surface`, файл `docs/research/x11-overlay-surface.md` (коміт 7233479). Перевірено за кодом Muffin 6.6.3 і 6.8.9 та Cinnamon 6.6.9 і 6.8.7; наживо вікно ще не показувалося.

- **Вікно.** Тип `_NET_WM_WINDOW_TYPE_NOTIFICATION`, `_NET_WM_BYPASS_COMPOSITOR = 2`, `_COMPTON_SHADOW = 0`. На Cinnamon воно малюється над панелями, меню, alt-tab і повноекранними вікнами, без анімації, тіні й фокуса. Не `TOOLTIP` (Muffin його пересуває) і не типи меню (Cinnamon вимикає ввід своїх панелей).
- **Миша** проходить крізь порожній input region (SHAPE).
- **Буфер:** `PutImage` смугами в pixmap, який стає фоном вікна, тож порожнього першого кадру не має бути. MIT-SHM не беремо, доки цього не вимагатиме вимірювання.
- **Повноекранні App.** На Cinnamon композитинг повертається, щойно з'являється Overlay. **На Xfce Overlay поверх повноекранних mpv та ігор SDL, найімовірніше, не видно**, обходу з нашого боку не знайдено.
- **Без композитора** (i3, вимкнений композитинг у Xfce чи MATE) прозорість стала б чорним прямокутником, тому вікно обрізається за формою тексту з обведенням, без м'якої тіні. Cinnamon композитить завжди.
- **Монітори й масштаб.** RandR 1.5 `RRGetMonitors`. Масштаб один на всі монітори й цілий: `Gdk/WindowScalingFactor` з XSETTINGS, потім `Xft.dpi / 96` з округленням, потім 1. `Xft.dpi` першим брати не можна, бо він залежить від розміру шрифту. Робоча область не потрібна, нинішніх правил розміщення досить.
- **Блокування екрана.** `ActiveChanged(true)` від `org.cinnamon.ScreenSaver` (6.6 і 6.8), `org.mate.ScreenSaver`, `org.xfce.ScreenSaver`; light-locker — `org.freedesktop.ScreenSaver`; i3lock не повідомляє нічого. На Cinnamon `org.freedesktop.ScreenSaver` оголошує цей сигнал, але не надсилає, тож `screen_lock.rs` з `platform-kde` тут мовчки не спрацював би.
- **Екран блокування.** На 6.8 він закриває Overlay. На 6.6, MATE і Xfce можливий короткий спалах, тому між `true` і `false` Peek key треба ігнорувати.
- **Пам'ять.** 8,3 МБ на 1080p, але ~85 МБ на 4K з масштабом 125 %: майже весь бюджет 100 МБ.
- **Rust:** `x11rb` 0.14 без системних бібліотек, працює з `calloop`, якщо перед кожним очікуванням вичерпати `poll_for_event()`.
