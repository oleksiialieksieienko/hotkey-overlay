# Hotkey Overlay на інших Linux-десктопах

Labels: wayfinder:map

## Destination

Специфікація `.scratch/linux-desktops/spec.md` плюс ADR про підтримку Linux-десктопів, достатні, щоб одразу нарізати тікети реалізації спільного X11-бекенда. Cinnamon на Linux Mint підтримується й тестується, решта X11-десктопів «має працювати, не перевірено». Для Wayland-десктопів специфікація дає лише порівняння: що можливо, чого бракує, за що братися наступним. Саму реалізацію ця мапа не виконує.

## Notes

- Вихідний запит — повідомлення користувача від 2026-12-24. Словник: [GLOSSARY.md](../../GLOSSARY.md) (терміни англійською, розмова й тікети українською). Попередня мапа: [Hotkey Overlay](../hotkey-overlay/map.md), її [spec.md](../hotkey-overlay/spec.md) чинна для всього, чого ця мапа не змінює.
- Навички: grilling і domain-modeling для grilling-тікетів, research для досліджень, prototype для прототипу. ADR кладемо в `docs/adr/`.
- Мапа, тікети й специфікація живуть у локальній гілці `linux-desktops` (від `dev`), окремо від `dev` і `main`. Її, а також гілки `research/*` і `prototype/*`, не публікуємо (див. `CLAUDE.md`).
- Вирішено під час складання мапи:
  - Лише сесія X11. У Wayland-сесії Cinnamon програма має зрозуміло сказати, що не підтримує її.
  - Версії: Linux Mint 22.x (Cinnamon 6.x) і Linux Mint 27 (Cinnamon 6.8). На X11 перевіряємо наявність потрібних можливостей, а не номер версії, тож інші системи не блокуємо.
  - Клавіші за замовчуванням поки не змінюємо: Peek key = ScrollLock, System peek key = Pause.
  - Порядок щодо Windows (тікети 31–35 попередньої мапи) вирішується, коли специфікація перетворюється на тікети; найімовірніше, Cinnamon іде після Windows.
- Факти про ноутбук користувача (2026-12-24): HP Spectre x360 13, вбудована клавіатура, один екран 1920×1080; Linux Mint 22.3, Cinnamon 6.6.9, Muffin 6.6.3, X11, X.Org 21.1.12 (сервер повідомляє 21.1.11; є XInput, XKB, SHAPE, XFIXES, Composite, RandR), xdg-desktop-portal 1.20.0 без GlobalShortcuts, glibc 2.39; масштаб 1, розмір тексту 1,3. Rust ще не встановлено: `sudo apt install rustup shellcheck`, потім `rustup default stable`.
- Факти про попит (2026-12-24): GamingOnLinux — KDE 61 %, GNOME 16 %, Cinnamon 7 %, лише віконний менеджер 6,5 %, Xfce 4 %, MATE 1 %; Wayland 81 %, X11 19 %. Серед X11 перші Cinnamon (34 %) і Xfce (21 %). Debian popcon: GNOME 61 тис., KDE 31 тис., Xfce 18 тис., Cinnamon 6 тис., MATE 6 тис. Вибірки зміщені до ентузіастів. Програми для Linux, що показує сполучення, поки утримуєш клавішу, не знайдено.

## Decisions so far

<!-- one line per resolved ticket: [title](issues/NN-slug.md): gist -->

- [X11: як відстежити утримання глобальної клавіші й не віддати її App?](issues/01-x11-hold-key.md): пасивний grab XInput2 через `x11rb`. Щоб інші клавіші доходили до App під час утримання, потрібен обхід, який має перевірити прототип. Pause на вбудованій клавіатурі, найімовірніше, не можна утримати. Grab треба обмежити в часі, щоб не завадити блокуванню екрана.
- [X11: як дізнатися активний App і його ідентифікатор?](issues/02-x11-active-app.md): `_NET_ACTIVE_WINDOW` подіями; App id = `desktop_file · wm_class · title`, де `desktop_file` обчислюється. Блоки `match.kde` підходять, якщо порівнювати їх з `desktop_file`, class та instance. «Немає App» визначає тип вікна.
- [X11: як показати прозорий, «прохідний» для миші текст поверх усього без фокусу?](issues/03-x11-overlay-surface.md): одне ARGB-вікно `override_redirect` типу `NOTIFICATION` з порожнім input region, буфер через `PutImage`. Без композитора — обрізання за формою тексту. На Xfce поверх повноекранних mpv та ігор Overlay, імовірно, не видно. Сигнал блокування на Cinnamon — `org.cinnamon.ScreenSaver`. Наживо ще не перевірено.

## Not yet specified

- Зміст System cheat sheet для Cinnamon: залежить від того, як формат розрізнятиме десктопи, і чи потрібні окремі файли для Xfce та MATE.
- Пам'ять на 4K з дробовим масштабом: буфер ~85 МБ майже вичерпує бюджет 100 МБ. Чи треба щось міняти, стане видно після вимірювань у прототипі. Самих правил розміщення досить.

## Out of scope

- Реалізація X11-бекенда: вже після пункту призначення.
- Wayland-сесія Cinnamon: порталу GlobalShortcuts там немає ([запит відкритий](https://github.com/linuxmint/xdg-desktop-portal-xapp/issues/26)). Повернутися, коли він з'явиться.
- Реалізація для GNOME, Hyprland, Sway, niri, COSMIC на Wayland: лише порівняння в специфікації, кожна — окрема мапа пізніше.
- KDE Plasma на X11 і версії до 6.8.
- Пакети (deb, Flatpak, AUR).
