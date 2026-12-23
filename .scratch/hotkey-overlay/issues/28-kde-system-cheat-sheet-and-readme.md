# 28: System cheat sheet для KDE і README для KDE

Status: resolved
Blocked by: 27

## What to build

Людина, що вперше встановила програму на KDE, утримує Pause і бачить корисну System cheat sheet KDE Plasma, а README пояснює, як встановити програму й тримати теку конфігурації в git чи хмарі.

## Acceptance criteria

- [x] Заготовку System cheat sheet KDE замінено справжнім змістом: стандартні сполучення Plasma 6, згруповані за Section, кілька з `highlight: true`. Файл валідний за схемою.
- [x] Людина вичитала список сполучень і Highlight і погодила його (запис у `## Comments`).
- [x] README для KDE англійською: збирання, `install` / `uninstall` / `quit`, прив'язка й зміна клавіш у System Settings → Shortcuts, тека конфігурації і symlink на неї, як зробити, щоб програми в терміналі ставили заголовок (для `title`), відомі обмеження KDE з [spec.md](../spec.md) розділ 6.

## Comments

### 2026-12-23: зроблено, лишилося погодити список сполучень

- **System cheat sheet KDE** (`cheat-sheets/system-kde.yaml`): 7 Section, 5 Highlight з довгим описом (`Meta+Left`, `Meta+W`, `Alt+Space`, `Shift+Meta+S`, `Meta+V`). Клавіші — типові для Plasma 6.8.4: звірено з типовими значеннями в `kglobalshortcutsrc`, `X-KDE-Shortcuts` і `kwin.kcfg`. З цих файлів не підтверджено `Shift+LeftDrag` (вікно в плитку) і тексти описів. Порядок модифікаторів — за `cheat-sheet-format.md` (`Shift+Meta+S`), KDE сам пише `Meta+Shift+S`.
- Новий тест: Highlight мають опис, а вся шпаргалка вміщається на 1920×1080 типовим шрифтом, без «+N more».
- **README** переписано повністю для KDE. Поради для tmux і Neovim не перевірено: їх на цій машині немає.
- `install` не перезаписує наявну `cheat-sheets/`, тож на вже налаштованій машині новий файл треба скопіювати вручну (README, розділ Update).

### 2026-12-23: список погоджено

Людина погодила список сполучень і Highlight без змін.
