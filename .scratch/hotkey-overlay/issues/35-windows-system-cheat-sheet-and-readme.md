# 35: System cheat sheet для Windows і README для Windows

Status: ready-for-agent
Blocked by: 33

## What to build

Людина, що вперше встановила програму на Windows, натискає Shift+ScrollLock і бачить корисну System cheat sheet Windows 11, а README пояснює встановлення, junction на теку конфігурації і запасний варіант автозапуску.

## Acceptance criteria

- [ ] Заготовку System cheat sheet Windows замінено справжнім змістом: стандартні сполучення Windows 11, згруповані за Section, кілька з `highlight: true`. Файл валідний за схемою.
- [ ] Людина вичитала список сполучень і Highlight і погодила його (запис у `## Comments`).
- [ ] README доповнено розділом для Windows англійською: збирання з Linux (`mingw-w64-gcc`), `install` / `uninstall` / `quit`, клавіші в Settings, тека конфігурації і junction (`mklink /J`), ярлик у Startup-папці як запасний варіант, якщо Run-ключ вимкнено політикою, відомі обмеження Windows з [spec.md](../spec.md) розділ 6.
