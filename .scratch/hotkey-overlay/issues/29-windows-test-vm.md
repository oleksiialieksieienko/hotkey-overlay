# 29: Тестове середовище Windows 11 у VM

Status: ready-for-human
Blocked by: —

## What to build

На домашньому комп'ютері є VM з Windows 11, у якій щодня перевіряється Windows-частина. Exe, зібраний на Linux, потрапляє у VM через спільну теку без копіювання вручну.

Рішення: [spec.md](../spec.md) розділ 7.2.

## Acceptance criteria

- [ ] VM з Windows 11 у KVM / virt-manager з `swtpm` і OVMF.
- [ ] Спільна тека між хостом і VM, exe з неї запускається.
- [ ] У VM можна під'єднати Keychron (USB passthrough), щоб перевіряти ScrollLock.
- [ ] У VM можна ввімкнути другий монітор (для перевірки розміщення).
- [ ] Короткий запис у `## Comments`: як запускати VM і де спільна тека.
