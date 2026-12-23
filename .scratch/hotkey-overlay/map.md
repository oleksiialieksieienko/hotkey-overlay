# Hotkey Overlay

Labels: wayfinder:map

## Destination

Специфікація `.scratch/hotkey-overlay/spec.md` плюс ADR на ключові рішення (стек, формат Cheat sheet, як визначати App на кожній ОС), достатні, щоб одразу розбити v1 на тікети реалізації для Windows 11 і KDE Plasma (Wayland). Саму реалізацію ця мапа не виконує.

## Notes

- Вихідні вимоги — повідомлення користувача від 2026-12-20. Словник: [GLOSSARY.md](../../GLOSSARY.md) (терміни англійською, розмова й тікети українською).
- Навички: grilling і domain-modeling для grilling-тікетів, research для досліджень, prototype для макетів. ADR кладемо в `docs/adr/`.
- Стек: **Rust**, чисте ядро плюс окремий код для кожної платформи (ADR [0002](../../docs/adr/0002-rust-core-and-platform-backends.md)).
- Структура файлів Cheat sheet і налаштувань має бути описана формально і чітко, щоб ШІ міг генерувати ці файли за описом.
- Вирішено під час складання мапи:
  - Overlay повністю пасивний: без прокрутки, пошуку, кліків. Якщо все не вміщається, частина Shortcut не показується, але Highlight показуються першими.
  - App без Cheat sheet: Peek key показує ідентифікатор App (як його бачить програма), а під ним System cheat sheet.
  - System cheat sheet — це два окремі файли, для Windows і для KDE Plasma. Сполучення застосунків вважаємо однаковими на обох ОС; винятки записуються окремим значенням для кожної ОС (див. тікет формату Cheat sheet).
  - Над вікнами, запущеними від імені адміністратора на Windows, Peek key не працює. Це прийняте обмеження.
- Гілки `research/*` — локальні: у репозиторію немає remote.

## Decisions so far

<!-- one line per resolved ticket: [title](issues/NN-slug.md): gist -->

- [KDE Plasma (Wayland): чи можна відстежити утримання глобальної клавіші без прав адміна?](issues/01-kde-hold-key.md): так, через портал GlobalShortcuts (є натискання і відпускання). Клавіша має бути одиночною некомбінованою, не модифікатором. На KDE її задає системний діалог, а не конфіг.
- [Rust чи альтернативи: які є варіанти стеку для цього Overlay?](issues/05-stack-candidates.md): серйозних аргументів проти Rust немає. Готового кросплатформного Overlay немає ніде, тож Overlay пишеться окремо для кожної платформи; лише Rust дає один `.exe` без runtime, зібраний з Linux.
- [KDE Plasma (Wayland): як дізнатися, який App зараз активний?](issues/02-kde-active-app.md): KWin script завантажується через D-Bus і повідомляє про кожну зміну активного вікна. Ключ App — `desktopFileName`, запасний — `resourceClass`. Потрібно кілька ключів для кожної ОС.
- [Windows 11: утримання клавіші, активний App, Overlay та автозапуск без прав адміна](issues/04-windows-platform.md): усе можливо без прав адміна: `WH_KEYBOARD_LL`, ім'я exe активного процесу (плюс AUMID), приховане layered-вікно, автозапуск через `HKCU\...\Run`. Непідписаний exe викликає попередження SmartScreen.
- [KDE Plasma (Wayland): як показати прозорий, «прохідний» для миші текст поверх усього без фокусу?](issues/03-kde-overlay-surface.md): wlr-layer-shell, шар `overlay`, порожній input region, `namespace="utility"` (інакше KWin 6.8 анімує появу). Rust: SCTK + cosmic-text + tiny-skia; поверхня розміром із вміст.
- [Як має виглядати Overlay?](issues/06-overlay-look.md): верхня половина для Highlight (удвічі більші, з довгим описом), нижня для решти. Обведення з тінню; три кольори глобально з перевизначенням для окремого App; один базовий розмір шрифту.
- [Який формат і яка формально описана структура файлу Cheat sheet?](issues/07-cheat-sheet-format.md): YAML + JSON Schema, одна Cheat sheet на файл, вкладені Section. Зіставлення — точні ключі для кожної ОС, при конфлікті перемагає перший файл за алфавітом. `keys` — вільний текст, за потреби окремий для кожної ОС. Highlight — поле Shortcut, без `id`. ADR [0001](../../docs/adr/0001-cheat-sheet-format.md).
- [Які клавіші будуть Peek key та System peek key і чи потрібен режим «натиснув — показалось»?](issues/08-peek-keys.md): Peek key = ScrollLock; System peek key = Pause на KDE і Shift+ScrollLock на Windows. Утримання за замовчуванням, перемикач тапом — за прапорцем `allow_toggle`. Два монітори → Overlay на моніторі без активного вікна; один монітор → поруч з вікном, якщо вільно ≥33 % ширини, інакше поверх.
- [На якому стеку писати Hotkey Overlay?](issues/09-tech-stack.md): Rust, workspace `core` (машина станів без системних викликів) + `platform-kde` / `platform-windows`. Текст для обох ОС малюють `cosmic-text` і `tiny-skia`, шрифт Inter вбудовано. Бюджет: ≤ 40 МБ у простої, показ ≤ 100 мс (баг > 200 мс). Перший тікет реалізації — «трасуюча куля» лише на KDE. ADR [0002](../../docs/adr/0002-rust-core-and-platform-backends.md).
- [Що зберігається в персональних налаштуваннях?](issues/10-personal-settings.md): Settings — один необов'язковий YAML-файл для обох ОС (схема з `schemars`, `format: 1`): `allow_toggle`, `min_side_percent`, `font_size` (логічні px), `colors` (тип як у Cheat sheet) і `windows.peek_key` / `system_peek_key` як строгий рядок. На KDE клавіш у файлі немає, їх змінюють у System Settings. Невідомі поля — помилка.
- [Як збирати, встановлювати, оновлювати й автозапускати Hotkey Overlay без прав адміна?](issues/11-install-and-distribution.md): бінарник встановлює себе сам (`install` / `uninstall` / `quit`, вивід у термінал) для одного користувача: KDE — `~/.local/bin` + `.desktop` + `~/.config/autostart`, Windows — `%LOCALAPPDATA%\Programs` + `HKCU\…\Run`. App id `io.github.oleksiialieksieienko.HotkeyOverlay`. Windows-exe збирається з `windows-gnu`, GUI-типу, без підпису. Новий екземпляр заміняє старий, оновлення — повторний `install`.
- [Де лежать Cheat sheet і Settings, як вони перечитуються і що робити з невалідним файлом?](issues/12-file-locations-and-loading.md): фіксована тека (`~/.config/hotkey-overlay/`, `%APPDATA%\HotkeyOverlay\`) з `settings.yaml` і `cheat-sheets/` (рекурсивно, обидва System cheat sheet разом); інший шлях — через symlink або junction. Зміни підхоплює `notify`. Невалідний файл → його остання валідна версія, помилка рядком в Overlay. Синхронізацію між ОС забезпечує сама структура.
- [Як у v1 поводитися з App, які ідентифікатор не розрізняє: браузер, термінал, `explorer.exe`, UWP?](issues/14-ambiguous-apps.md): `match` отримує поле `title` (підрядки, лише разом із ключем App), конкретніша Cheat sheet перемагає. Робочий стіл, taskbar і оболонка Windows, `plasmashell` на KDE — стан «немає App», показується System cheat sheet. AUMID: вікно → процес → `CoreWindow`. App id показує й заголовок. Програми в терміналі без заголовка і згорнуті UWP — відомі обмеження v1.
- [Зібрати `spec.md` і перевірити, що за нею можна нарізати тікети реалізації](issues/15-assemble-spec.md): [spec.md](spec.md) погоджено. Спершу KDE до кінця, потім Windows (12 тікетів реалізації). Windows тестується у VM, на справжньому комп'ютері — один сеанс після `install`. Overlay — один буфер. `install` сам знімає позначку «з інтернету». Інтерфейс англійською.

## Not yet specified

Немає. Пункт призначення досягнуто: [spec.md](spec.md) погоджено, відкритих тікетів немає. Далі — тікети реалізації за розділом 8 специфікації.

## Out of scope

- macOS, GNOME, X11 та інші DE на Linux: можлива окрема мапа пізніше.
- GUI-редактор Cheat sheet, автоматичний імпорт сполучень із застосунків.
- Публікація шпаргалок у публічному GitHub-репозиторії, питання «один репозиторій чи два», процес приймання внесків від інших: наступний етап. Тоді ж винести з файлів Cheat sheet перевизначення кольорів для окремого App і Highlight у персональні налаштування та ввести стабільне посилання на Shortcut (див. [Як має виглядати Overlay?](issues/06-overlay-look.md) і [Який формат і яка формально описана структура файлу Cheat sheet?](issues/07-cheat-sheet-format.md)).
- Реалізація застосунку: це вже після пункту призначення.
