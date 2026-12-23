# 05: Команда `hotkey-overlay apps` на Windows

Status: ready-for-agent
Blocked by: 02, [Активний App на Windows](../../hotkey-overlay/issues/31-windows-active-app.md), [Повний `install` на Windows](../../hotkey-overlay/issues/33-windows-full-install.md)

## What to build

Те саме, що на KDE, з ключами `exe` і `aumid`.

Рішення: [spec.md](../spec.md), розділ «`hotkey-overlay apps`».

## Acceptance criteria

- [ ] Друкує `exe` і AUMID (якщо є) кожного відкритого App без повторів, визначаючи їх тим самим кодом, що й активний App.
- [ ] Робочий стіл, панель завдань та інша оболонка не показуються.
- [ ] Заголовки є лише з `--titles`.
- [ ] Скіл згадує шлях до програми на Windows на випадок, якщо її немає в `PATH`.
- [ ] Перевірено у VM.
