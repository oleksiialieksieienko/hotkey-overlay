# Як програма встановлюється, запускається й пише лог на Cinnamon?

Type: grilling
Status: open
Blocked by: 04, 08

## Question

`install.sh` пускає лише KDE Plasma 6.8+ на Wayland, а `install` розраховує на діалог порталу й запуск через systemd-юніт `app-…@autostart`.

Вирішити:
- які перевірки лишити в `install.sh` для X11 і що він каже на непідтримуваних сесіях;
- автозапуск через `~/.config/autostart` на Cinnamon, Xfce, MATE та i3 (де XDG autostart немає); вимикання в налаштуваннях десктопа;
  - i3 запускає такі записи лише через `dex`; автозапуск має містити повний шлях, бо `~/.local/bin` може з'явитися в `PATH` лише після наступного входу;
- де лог, якщо десктоп не запускає автозапуск через systemd;
- `~/.local/bin` і `PATH`, меню, `uninstall`, зміна сесії KDE ↔ Cinnamon на тому самому комп'ютері;
- які System cheat sheet копіює `install` (зараз `kde` і `windows` разом).
