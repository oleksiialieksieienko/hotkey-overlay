# Як формат Cheat sheet розрізнятиме десктопи, крім KDE і Windows?

Type: grilling
Status: open
Blocked by: 02, 04

## Question

Зараз `match`, `keys` і `system` знають лише `windows` і `kde` ([ADR 0001](../../../docs/adr/0001-cheat-sheet-format.md)), а невідомі поля — помилка.

Вирішити:
- `match`: новий блок для X11 (`x11`? `linux`?) чи наявний `kde`, якщо ідентифікатори збігаються; чи мають готові Cheat sheet, написані на KDE, працювати на Cinnamon без змін;
  - Факти: [X11: як дізнатися активний App і його ідентифікатор?](02-x11-active-app.md). Блоки `kde` можуть підійти без змін, якщо порівнювати їх з `desktop_file`, class та instance, а збіг за `desktop_file` вважати сильнішим;
- приклад VS Code в `schema/cheat-sheet-format.md` застарів: App тепер називається `com.microsoft.VSCode`;
- `keys`: сполучення App на Linux зазвичай однакові, тож чи не має `kde` означати «Linux», і що робити з наявними файлами;
- `system`: окрема System cheat sheet для кожного десктопа (`cinnamon`, `xfce`, …), і що показувати на десктопі без власної;
- терміни в [GLOSSARY.md](../../../GLOSSARY.md) (System cheat sheet, App id), JSON Schema, `skill/SKILL.md` і чи потрібен `format: 2`.
