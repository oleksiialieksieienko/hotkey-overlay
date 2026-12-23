# 20: Зіставлення до кінця і System peek key на KDE

Status: resolved
Blocked by: 19

## What to build

Overlay показує правильну Cheat sheet у всіх випадках з [spec.md](../spec.md) розділ 2.2. Утримання Pause показує System cheat sheet KDE. Коли Cheat sheet для App немає, людина бачить «No cheat sheet for `<App id>`» і під ним System cheat sheet. На робочому столі й панелі (`plasmashell`) видно System cheat sheet без рядка App id.

Рішення: [ADR 0001](../../../docs/adr/0001-cheat-sheet-format.md); [Неоднозначні App](14-ambiguous-apps.md); [Формат Cheat sheet](07-cheat-sheet-format.md) з коментарями; [Клавіші](08-peek-keys.md).

## Acceptance criteria

- [x] `title` (підрядки заголовка без урахування регістру) діє лише разом із ключем App тієї ж ОС; Cheat sheet з `title` перемагає Cheat sheet без нього.
- [x] Серед однаково конкретних перемагає перший шлях відносно `cheat-sheets/` (роздільник `/`, без урахування регістру); решта ігнорується, у лозі попередження, у Overlay рядок помилки про конфлікт. Те саме правило для двох System cheat sheet однієї ОС.
- [x] Стан «немає App» (`plasmashell`) → System cheat sheet без рядка App id.
- [x] Cheat sheet не знайдено → рядок «No cheat sheet for `desktop_file · resource_class · заголовок`» і під ним System cheat sheet.
- [x] System cheat sheet для поточної ОС немає → рядок помилки «No system cheat sheet for KDE»; запасної вбудованої не підставляємо.
- [x] System peek key прив'язується через портал (побажання — Pause) і показує System cheat sheet KDE. Якщо утримуються обидві клавіші, показується та, що натиснута пізніше.
- [x] `system:` і `match` разом — помилка; словник у `keys` системного файлу — помилка.
- [x] У репозиторії лежить заготовка System cheat sheet KDE і Windows (кілька Shortcut), вбудована в бінарник для майбутнього `install`. Справжній зміст — у [28](28-kde-system-cheat-sheet-and-readme.md) і [35](35-windows-system-cheat-sheet-and-readme.md).
- [x] Усі правила зіставлення покриті unit-тестами ядра.

## Comments

### 2026-12-21: з тікета 19

- `CheatSheet::fits` уже вимагає збігу підрядка `title`, якщо він заданий, але `Library::find` бере першу Cheat sheet за шляхом, тож шпаргалка з `title` поки програє шпаргалці без нього, чий шлях іде раніше.
- Файл з `match` і `system` разом або без жодного зараз проходить перевірку (без жодного — мовчки ні з чим не збігається). Словник у `keys` системного файлу теж приймається. Схему (`schema/cheat-sheet.schema.json`) треба доповнити так само.
- Порожній рядок у `title` (`title: [""]`) збігається з будь-яким заголовком; варто відхиляти його схемою (`minLength: 1`).

### 2026-12-21: зроблено

Зроблено:
- **Формат.** `CheatSheet` тепер перевірений тип з `target: Target` (`App(Match)` або `System(System)`), що будується з сирого `CheatSheetFile` через `TryFrom`. Помилки: `match` і `system` разом, жодного з них, словник у `keys` системного файлу, `title` без ключа App тієї ж ОС, порожній рядок у `title`. Схема доповнена так само (`oneOf`, `if/then` для рядкових `keys` у системному файлі й для `title`, `minLength` через `Text`). У цих перевірок немає рядка й колонки (serde-saphyr не дає місця для помилки з `TryFrom`), тож рядок помилки — `шлях — повідомлення`, а повідомлення називає поле чи Shortcut.
- **Зіставлення** (`Library::find`): Cheat sheet з `title` (`Fit::KeyAndTitle`) перемагає без нього (`Fit::Key`); серед однаково конкретних перемагає перший шлях (без урахування регістру), решта — конфлікти `cheat-sheets/b.yaml — ignored: cheat-sheets/a.yaml is for the same app`. Менш конкретні програють без конфлікту. Конфлікт App визначається для поточного вікна (а не під час завантаження): він видно, поки активний цей App, а в лог іде один раз на завантажену бібліотеку.
- **System cheat sheet.** Друга System cheat sheet тієї ж ОС — помилка завантаження `ignored: … is the system cheat sheet for KDE`. Нема System cheat sheet — помилка `No system cheat sheet for KDE` першою в списку помилок (щоб `+N more` її не сховав), лише коли System cheat sheet треба показати.
- **Що показує Overlay** (згори вниз): рядок помилки; `No cheat sheet for <App id>`, якщо Cheat sheet не знайдено; Cheat sheet або System cheat sheet. Стан «немає App» — `plasmashell` (`desktop_file` `org.kde.plasmashell` або `resource_class` `plasmashell`, `ActiveWindow::is_shell`) **і відсутність активного вікна**: System cheat sheet без рядка App id; «No active app» більше немає.
- **System peek key**: другий shortcut порталу `system-peek` з побажанням `Pause`, події `SystemPeekPressed/Released`. Ядро тримає порядок натиснутих клавіш: показує натиснуту пізніше, а коли її відпущено, а перша ще утримується, — знову вміст першої. `Core::new` тепер приймає ОС.
- **Заготовки** `cheat-sheets/system-kde.yaml` і `system-windows.yaml` (по 5 Shortcut) у корені репозиторію, вбудовані як `SYSTEM_CHEAT_SHEETS` у ядрі; тест перевіряє, що вони валідні. `cheat-sheet-format.md` доповнено розділами про пріоритет і System cheat sheet.
- Тести: 63 у ядрі (+15), 10 у platform-kde.

Відкрито:
- На десктопі вручну не перевіряли (Pause через портал, `plasmashell`): встановлена копія ще без одного екземпляра (тікет 26). Діалог порталу на KDE 6.8.4 міг не з'явитися і для Pause (див. коментар у 27): тоді клавішу треба ввімкнути в System Settings → Shortcuts → Hotkey Overlay.
- `SYSTEM_CHEAT_SHEETS` поки використовує лише тест; копіювання — тікет 27.
