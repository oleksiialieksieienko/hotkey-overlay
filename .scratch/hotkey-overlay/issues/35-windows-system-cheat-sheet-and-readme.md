# 35: System cheat sheet для Windows і README для Windows

Status: resolved
Blocked by: 33

## What to build

Людина, що вперше встановила програму на Windows, натискає Shift+ScrollLock і бачить корисну System cheat sheet Windows 11, а README пояснює встановлення, junction на теку конфігурації і запасний варіант автозапуску.

## Acceptance criteria

- [x] Заготовку System cheat sheet Windows замінено справжнім змістом: стандартні сполучення Windows 11, згруповані за Section, кілька з `highlight: true`. Файл валідний за схемою.
- [x] Людина вичитала список сполучень і Highlight і погодила його (запис у `## Comments`).
- [x] README доповнено розділом для Windows англійською: збирання з Linux (`mingw-w64-gcc`), `install` / `uninstall` / `quit`, клавіші в Settings, тека конфігурації і junction (`mklink /J`), ярлик у Startup-папці як запасний варіант, якщо Run-ключ вимкнено політикою, відомі обмеження Windows з [spec.md](../spec.md) розділ 6.

## Comments

### 2026-12-24: зроблено, лишилося погодити список сполучень

- **System cheat sheet Windows** (`cheat-sheets/system-windows.yaml`): 7 Section, 5 Highlight з довгим описом (`Win+Left`, `Win+Tab`, `Win+X`, `Shift+Win+S`, `Win+V`). Сполучення звірено зі [сторінкою Microsoft](https://support.microsoft.com/en-us/windows/keyboard-shortcuts-in-windows-dcc61a57-8ff0-cffe-9796-cb9706c75eec). З неї не підтверджено, що `Win+Up`/`Win+Down` після `Win+Left` дає чверть екрана, що `Win+Down` спершу відновлює розгорнуте вікно, і що саме є в меню `Win+X`. Порядок модифікаторів — за `cheat-sheet-format.md` (`Shift+Win+S`), Microsoft пише `Win+Shift+S`.
- Тест про Highlight і розмір 1920×1080 тепер перевіряє обидві System cheat sheet.
- **README**: встановлення на Windows, Defender, Startup-папка, клавіші, junction, обмеження, лог. Команди для junction перевірено у VM дослівно. Запуск через ярлик у Startup-папці не перевірено.
- Skill для агентів тепер знає шлях до exe на Windows.

### 2026-12-24: список погоджено

Людина погодила список сполучень і Highlight без змін.
