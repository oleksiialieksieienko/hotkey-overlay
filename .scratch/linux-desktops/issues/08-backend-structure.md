# Як ділиться код Linux-бекендів і як один бінарник обирає потрібний?

Type: grilling
Status: open
Blocked by: 01, 02, 03, 04

## Question

Зараз у Linux-збірці один крейт, `platform-kde`, і в ньому поряд з KDE-специфічним (портал, KWin, layer-shell) є загальне для Linux: `config_watch`, `instance`, `install`, `screen_lock`.

Вирішити:
- крейти: `platform-x11` плюс спільний `platform-linux`, чи інакше; де межа, щоб потім додати Wayland-десктопи без переробки;
- `screen_lock` не можна просто зробити спільним: на Cinnamon сигнал надсилає інше ім'я D-Bus ([X11: як показати прозорий, «прохідний» для миші текст поверх усього без фокусу?](03-x11-overlay-surface.md));
- один бінарник з обома бекендами чи окремі; як він обирає бекенд (`XDG_SESSION_TYPE`, `WAYLAND_DISPLAY`, `XDG_CURRENT_DESKTOP`) і що каже на непідтримуваній сесії, зокрема Cinnamon на Wayland;
- що з ядра прив'язано до KDE під час компіляції і має обиратися під час запуску (`System`, `AppKeys`);
- бюджет і подієва модель з [ADR 0002](../../../docs/adr/0002-rust-core-and-platform-backends.md).

Результат: ADR про підтримку Linux-десктопів.
