# 22: Settings з файлу

Status: resolved
Blocked by: 20, 21

## What to build

Людина пише `settings.yaml` у теці конфігурації, перезапускає програму, і Overlay бере звідти базовий розмір шрифту й кольори. Файл необов'язковий: без нього все працює зі значеннями з коду. Невалідний Settings під час старту дає значення за замовчуванням і рядок помилки в Overlay.

Рішення: [spec.md](../spec.md) розділ 3; [Settings](10-personal-settings.md); [Де лежать файли](12-file-locations-and-loading.md).

## Acceptance criteria

- [x] Типи Settings: `format: 1`, `allow_toggle`, `min_side_percent` (ціле 0–100), `font_size` (ціле 10–48), `colors` (той самий тип, що в Cheat sheet), `windows: {peek_key, system_peek_key}`. Блоку `kde:` схема не дозволяє.
- [x] `windows.*` — строгий рядок: нуль або більше модифікаторів з `Ctrl`, `Alt`, `Shift`, `Win`, потім рівно одна клавіша з фіксованого словника, через `+`. Розбір і перевірка в ядрі; однакові клавіші й клавіша лише з модифікаторів — помилка.
- [x] `settings.schema.json` генерується `schemars` і комітиться разом із `settings-format.md` (поля, приклад, чому на KDE клавіш немає і як змінити їх у System Settings → Shortcuts). Тест стежить за застарілою схемою.
- [x] Відсутній чи порожній файл — не помилка. Невалідний — значення за замовчуванням і рядок помилки, як для Cheat sheet.
- [x] Порядок пріоритету кольорів: код → Settings → `colors` у Cheat sheet поточного App. `font_size` застосовується до розкладки.
- [x] Покрито unit-тестами ядра.

## Comments

### 2026-12-23: зроблено

- **Модуль** `crates/core/src/settings.rs`: `Settings` (з типовими значеннями: `allow_toggle: false`, `min_side_percent: 33`, `font_size: 17`, кольори з коду, `ScrollLock` / `Shift+ScrollLock`), `parse_settings(yaml)` і `load_settings(config_dir) -> LoadedSettings { settings, error }`. Поля, яких немає у файлі, беруть типові значення; `format: 1` обов'язкове, щойно у файлі є хоч одне поле. Порожній файл, файл лише з коментарем і відсутній файл — типові значення без помилки.
- **Клавіші Windows** (`KeyCombination`): модифікатори `Ctrl`, `Alt`, `Shift`, `Win`, потім одна клавіша зі словника: `A`–`Z`, `0`–`9`, `F1`–`F24`, `Esc`, `Tab`, `Space`, `Enter`, `Backspace`, `Insert`, `Delete`, `Home`, `End`, `PgUp`, `PgDn`, `Up`, `Down`, `Left`, `Right`, `PrintScreen`, `ScrollLock`, `Pause`, `CapsLock`, `NumLock`. Регістр важить.
- **Ядро:** нова подія `Event::SettingsLoaded`. Кольори: код → Settings → `colors` у Cheat sheet (так само для System cheat sheet і коли шпаргалки немає взагалі). `font_size` іде в розкладку; зміна розміру під час показу розкладає Overlay заново. Помилка Settings стоїть у тому ж рядку помилок, що й помилки Cheat sheet: за шляхом `cheat-sheets/…` < `settings.yaml`, тож помилка Cheat sheet показується першою, а Settings додає «+N more».
- **Схема й документ:** `schema/settings.schema.json` (генерує `schemars`, тест стежить за застарілістю) і `schema/settings-format.md` (тест перевіряє, що кожен YAML-приклад у ньому валідний). Документ формату Cheat sheet тепер згадує шар Settings у порядку кольорів. Спільні перевірки схем винесено в `crates/core/src/schema_files.rs`.
- `main.rs` на KDE читає Settings під час старту, перед Cheat sheet. Перечитування й остання валідна версія — тікет 23.
- 23 нові тести (парсер, клавіші, завантаження, схема) і 4 на `Core`.

Рішення, яких не було в тікеті 10 (прошу підтвердити):
- **Модифікатори лише в порядку `Ctrl+Alt+Shift+Win`** і кожен раз: `Shift+Ctrl+F12` — помилка. Так `pattern` у схемі точно збігається з тим, що приймає програма (інакше схема пропускала б `Ctrl+Ctrl+A`), а порядок той самий, що в нотації документа Cheat sheet.
- **`null`** для полів (`font_size: ~`) означає «типове значення»; схема це дозволяє.
- Словник клавіш вище — мій вибір: тікет 10 давав лише «F1–F24, ScrollLock, Pause, Insert, літери, цифри тощо».
- Cheat sheet, що зникла між переліком теки і читанням, тепер просто пропускається, а не дає помилку введення-виведення (спільне читання файлу з Settings).
