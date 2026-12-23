# 18: Мінімальний `install` на KDE і вимірювання бюджету

Status: resolved
Blocked by: 17

## What to build

Людина запускає `hotkey-overlay install`, і програма копіює себе в стандартне місце, створює `.desktop`-файл і запускає встановлену копію. На встановленій копії вимірюється бюджет з [spec.md](../spec.md) розділ 4. Цим закінчується «трасуюча куля» на KDE (розділ 7.1).

Автозапуску, `uninstall`, `quit` і одного екземпляра тут ще немає.

## Acceptance criteria

- [x] `install` копіює бінарник у `~/.local/bin/hotkey-overlay`, пише `~/.local/share/applications/io.github.oleksiialieksieienko.HotkeyOverlay.desktop` і запускає встановлену копію. Вивід у термінал, ненульовий код виходу при помилці.
- [x] `--version` виводить версію і git-хеш.
- [x] Програму видно в меню і KRunner.
- [x] Виміряно й записано в `## Comments`: PSS у простої (≤ 40 МБ), PSS під час показу (≤ 100 МБ), затримка від натискання до першого кадру через `wp_presentation` або `wl_surface.frame` (ціль ≤ 100 мс, баг > 200 мс). Якщо бюджет не виконується, оптимізуємо в цьому тікеті.

## Comments

### 2026-12-21: зроблено й виміряно, бюджет виконується з великим запасом

Зроблено:
- `hotkey-overlay install` (`crates/platform-kde/src/install.rs`) копіює `/proc/self/exe` у `~/.local/bin/hotkey-overlay` через тимчасовий файл поруч і `rename`. Так заміна працює, навіть коли старий бінарник запущений (пряме копіювання дало б `ETXTBSY`), і коли `install` запускають із самого `~/.local/bin`. `.desktop` пишеться в `$XDG_DATA_HOME/applications/` (за замовчуванням `~/.local/share/applications/`) з абсолютним шляхом в `Exec`, бо `~/.local/bin` може не бути в `PATH` сеансу. Шлях лапкується за Desktop Entry spec. Шаблон — `crates/platform-kde/assets/…desktop.in` з `@EXEC@` (інструкція з тікета 16 копіювати його вручну більше не діє: тепер є `install`).
- Встановлена копія запускається через `systemd-run --user` як `app-io.github.oleksiialieksieienko.HotkeyOverlay@<мс>.service`, так само як Plasma запускає програми з меню. Вона не залежить від терміналу, а лог іде в `journalctl --user` (spec, розділ 3). `install` друкує ім'я юніту і команду для журналу.
- `--version` / `-V`: `hotkey-overlay 0.1.0 (<12 символів git-хешу>)` з `build.rs`, `unknown` без git.
- Помилки: `Install failed: …` у stderr, код виходу 1.
- Тести: 6 у `install` (свіжа установка, заміна запущеного бінарника, установка з самого себе, три випадки `Exec`).

Перевірено на KDE 6.8.4 / KWin 6.8.4, монітор 3440×1440, масштаб 1, release-збірка:
- `install` → сервіс `active running`. `register_host_app` проходить, KWin script завантажується. Повторний `install` з `~/.local/bin/hotkey-overlay` працює.
- Меню й KRunner: `kbuildsycoca6 --menutest` показує `Utilities/ io.github.oleksiialieksieienko.HotkeyOverlay.desktop` (меню і KRunner беруть програми з того самого sycoca).
- **PSS у простої:** 5.4 МБ (`Pss` у `/proc/<pid>/smaps_rollup`, з них анонімних 0.7 МБ), 2 потоки, CPU 0 %. Межа 40 МБ.
- **PSS під час показу:** найбільше 6.1 МБ за 11 тисяч вимірів (кожні 20 мс) протягом 11 натискань. Межа 100 МБ.
- **Затримка до першого кадру** (`wl_surface.frame` після сигналу `Activated` порталу, `--verbose`), 11 натискань: 1.1–5.0 мс, медіана 2.9 мс. Буфер комітиться через 0.1–2.5 мс. Ціль 100 мс. **Це не повний шлях:** час від фізичного натискання до сигналу порталу (KWin → kglobalaccel → xdg-desktop-portal-kde → D-Bus) програма не бачить і не виміряла. На око затримки не видно.
- Виміряна збірка — з незакоміченого дерева поверх `0ac980a`; `--version` не позначає незакомічені зміни, тож показував `0ac980a6956e`.

Оптимізувати нічого не довелося.

Відкрито:
- Після першого `install` діалог порталу **не з'явився**. KDE записав `peek=none,ScrollLock,…` (ScrollLock лише як типову клавішу), і програма попередила в журналі: «The Peek key is not bound». Людина прив'язала клавішу в System Settings → Shortcuts → Hotkey Overlay (галочка біля типової ScrollLock). Spec (розділ 5, тікет 11) очікує діалог одразу під час `install`, а при скасуванні — підказку саме в терміналі. Зараз підказка є лише в журналі запущеної копії. Передано в [тікет 27](27-kde-install-prepares-config.md) (коментар там): чому KDE не показує діалог і як `install` дізнається, що клавішу не прив'язано.
- Одного екземпляра ще немає: повторний `install` за запущеної копії запустить другу, і вони ділитимуть один KWin script. До тікета 26 стару копію треба зупинити вручну: `systemctl --user stop 'app-io.github.oleksiialieksieienko.HotkeyOverlay@*'`.

