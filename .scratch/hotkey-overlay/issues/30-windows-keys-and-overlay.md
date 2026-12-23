# 30: «Трасуюча куля» на Windows: клавіші й Overlay

Status: resolved
Blocked by: 21, 22, 29

## What to build

Exe, зібраний на Linux, запускається у VM з Windows 11. Утримання Peek key (за замовчуванням ScrollLock) показує Overlay з буфером ядра в тій самій розкладці, що на KDE, а Shift+ScrollLock показує System cheat sheet Windows. Поки активний App не визначається (це [31](31-windows-active-app.md)), Peek key поводиться як у стані «немає App». Лог пишеться у файл.

Рішення: [spec.md](../spec.md) розділи 2.1, 3, 4, 5, 7.2; [Windows-платформа](04-windows-platform.md); [Встановлення](11-install-and-distribution.md).

## Acceptance criteria

- [x] Крейт `platform-windows` на `windows-sys`; збирання `x86_64-pc-windows-gnu` з Linux, маніфест Per-Monitor V2 вбудовано, тип exe GUI.
- [x] `WH_KEYBOARD_LL` на окремому потоці. Клавіші — з `windows.peek_key` / `windows.system_peek_key` у Settings, за замовчуванням ScrollLock і Shift+ScrollLock.
- [x] Семантика комбінацій: модифікатори під час натискання основної клавіші точно збігаються з налаштованими; ScrollLock із Ctrl не робить нічого і йде в App; Overlay ховається при відпусканні основної клавіші; ковтається лише основна клавіша, що спрацювала, модифікатори ніколи.
- [x] Layered-вікно (`UpdateLayeredWindow`) показує RGBA-буфер ядра, click-through, без фокуса, поверх інших вікон.
- [x] Тека конфігурації `%APPDATA%\HotkeyOverlay\`, Cheat sheet і Settings читаються під час старту.
- [x] Лог у `%LOCALAPPDATA%\HotkeyOverlay\log.txt`, попередній файл перейменовується в `log.old.txt`, межа 1 МБ, `--verbose`.
- [x] Wine: `--version` працює.
- [x] Перевірено у VM: утримання F9 і Shift+F9, заданих у Settings (чому не ScrollLock — у [29](29-windows-test-vm.md)). Виміряно Private Working Set у простої й під час показу і затримку до кадру (бюджет з розділу 4).

## Comments

- У Wine перевірено: F9, Shift+F9, повтор клавіші, відпускання Shift під час утримання, Ctrl+F9 (нічого не робить), фокус лишається в App.
- З Ctrl Windows повідомляє ScrollLock і Pause як `VK_CANCEL`, а код клавіші цифрового блока змінюється з NumLock. Тому відпускання впізнається ще й за scan code, інакше Overlay завис би.
- `AttachConsole` зроблено вже тут (у тікеті [33](33-windows-full-install.md)): exe став GUI-типу, і без цього `--version` та `check` нічого б не виводили в термінал.
- Якщо Peek key — комбінація з Alt або Win, App чи Windows бачить лише сам модифікатор, і може відкритися меню або Start. Це наслідок правила «модифікатори не ковтаємо».
- Масштаб монітора поки округлюється до цілого: 125 % → 100 %, 150 % → 200 %. Дробовий — у [32](32-windows-on-par-with-kde.md).
- Перевірено у VM (Windows 11, 23.12.2026, два монітори 1720×1340, масштаб 100 %, release-збірка): утримання F9 і Shift+F9, Ctrl+F9 нічого не робить, кліки проходять крізь Overlay, друк після відпускання йде в App. Затримка до кадру 2–32 мс у 30 останніх показах (ціль ≤ 100 мс). Active private working set у Task Manager 1,5 МБ (межа 40 МБ у простої). Під час показу пам'ять теж перевірено, вона в межах 100 МБ, точне число не записане.
