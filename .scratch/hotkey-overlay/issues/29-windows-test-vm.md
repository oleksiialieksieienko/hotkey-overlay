# 29: Тестове середовище Windows 11 у VM

Status: resolved
Blocked by: —

## What to build

На домашньому комп'ютері є VM з Windows 11, у якій щодня перевіряється Windows-частина. Exe, зібраний на Linux, потрапляє у VM через спільну теку без копіювання вручну.

Рішення: [spec.md](../spec.md) розділ 7.2.

## Acceptance criteria

- [x] VM з Windows 11 у KVM / virt-manager з `swtpm` і OVMF.
- [x] Спільна тека між хостом і VM, exe з неї запускається.
- [x] Натискання клавіш доходять до VM через її вікно, без USB passthrough.
- [x] У VM можна ввімкнути другий монітор (для перевірки розміщення).
- [x] Короткий запис у `## Comments`: як запускати VM і де спільна тека.

## Comments

**VM** `win11` (libvirt, `qemu:///system`): запуск `virsh -c qemu:///system start win11`, екран `virt-viewer --connect qemu:///system win11`, вимкнення `virsh -c qemu:///system shutdown win11`. Налаштування — у `virt-manager`. Secure Boot підтримується, але вимкнений: у прошивці Arch немає ключів Microsoft.

**Спільна тека**: `target/x86_64-pc-windows-gnu` на хості — це диск `Z:` у VM, лише для читання (virtiofs, у VM потрібен WinFsp). Збірка `cargo build --target x86_64-pc-windows-gnu`, запуск `Z:\debug\hotkey-overlay.exe`. Після `cargo clean` треба зібрати exe знову і перезапустити VM.

**Клавіші**: Keychron у VM не передаємо, бо тоді клавіатура не працює на хості. ScrollLock на хості перехоплює Hotkey Overlay для KDE, тому Settings у VM задають інші клавіші: `windows.peek_key: F9`, `windows.system_peek_key: Shift+F9`. Сам ScrollLock перевіряється на справжньому комп'ютері ([34](34-windows-acceptance.md)).

**Другий монітор**: у `virt-viewer` меню View → Displays → Display 2, у Windows — Settings → System → Display → Extend these displays. Вікно `virt-manager` показує лише один монітор.
