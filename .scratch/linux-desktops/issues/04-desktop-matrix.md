# Чим відрізняються Linux-десктопи, їхні версії та дистрибутиви для Hotkey Overlay?

Type: research
Status: claimed
Blocked by: —

## Question

Що з потрібного Hotkey Overlay дає кожен десктоп, починаючи з якої версії, і наскільки це стабільне між версіями?

Потрібне: утримання глобальної клавіші; активний App (id, заголовок, геометрія); Overlay поверх усього без фокусу; сигнал блокування екрана; автозапуск.

З'ясувати:
- **Wayland-десктопи**: GNOME, KDE Plasma, Hyprland, Sway, niri, COSMIC, Cinnamon 6.8. Для кожного: портал GlobalShortcuts (і чи є `Deactivated`) або власний API; активне вікно (`wlr-foreign-toplevel-management`, `ext-foreign-toplevel-list`, `cosmic-toplevel-info`, IPC, розширення GNOME Shell); `wlr-layer-shell`. Чи є спільна концепція для всіх, чи лише для груп. Для GNOME: чи обов'язкове розширення і як часто його ламають нові версії.
- **X11-десктопи**: Cinnamon, Xfce, MATE, i3 — у чому реально відрізняються. Хто й коли прибирає X11-сесію (GNOME 50, Plasma 6.8, Mint 27 і далі, Xfce, дистрибутиви). Яка сесія стандартна в Mint 27 і коли відкриється оновлення 22.x → 27.
- **Дистрибутиви**: glibc (збираємо на Ubuntu 22.04, 2.35), musl, NixOS, immutable-системи, версії xdg-desktop-portal, systemd, `~/.local/bin` у `PATH`, XDG autostart, журнал.
- **Висновок**: таблиця плюс порядок, за що братися після X11 (GNOME чи Hyprland/Sway/niri), з оцінкою, що можна спільно використати з `platform-kde`.

Findings: гілка `research/desktop-matrix`, файл `docs/research/desktop-matrix.md`.
