# Hotkey Overlay — специфікація v1

Status: погоджено в тікеті [Зібрати `spec.md` і перевірити, що за нею можна нарізати тікети реалізації](issues/15-assemble-spec.md)

Hotkey Overlay показує поверх екрана Cheat sheet активного App, поки утримується Peek key. Overlay — лише текст, без фону й рамок. Терміни — за [GLOSSARY.md](../../GLOSSARY.md). Документ не повторює деталі, а посилається на тікет або ADR, де лежить рішення. Якщо тут і в тікеті написано різне, правильний тікет, а цей документ треба виправити.

## 1. Межі v1

- **Платформи:** KDE Plasma 6.8+ на Wayland (xdg-desktop-portal ≥ 1.21) і Windows 11. Старіші версії не підтримуються і не тестуються ([ADR 0002](../../docs/adr/0002-rust-core-and-platform-backends.md)).
- **Без прав адміна і без root** на обох ОС, встановлення для одного користувача.
- **Поза межами:** macOS, GNOME, X11, GUI-редактор, імпорт сполучень із застосунків, публічний репозиторій шпаргалок (див. Out of scope у [мапі](map.md)).

## 2. Поведінка

### 2.1. Клавіші

[Які клавіші будуть Peek key та System peek key…](issues/08-peek-keys.md)

| | Peek key | System peek key |
|---|---|---|
| KDE | ScrollLock | Pause |
| Windows | ScrollLock | Shift+ScrollLock |

- Утримання показує Overlay, відпускання ховає. З `allow_toggle: true` тап (< ~300 мс) «прилипає» Overlay; повторний тап ховає, інша клавіша перемикає вміст, блокування екрана ховає.
- Клавішу ковтає система, App її не бачить.
- KDE: клавіші прив'язує портал GlobalShortcuts під час першого `install`: KDE показує діалог із запропонованими ScrollLock і Pause, де їх можна замінити іншими. Далі їх змінюють у System Settings → Shortcuts ([KDE Plasma (Wayland): чи можна відстежити утримання…](issues/01-kde-hold-key.md)). Windows: клавіші задаються в Settings.
- **Комбінації на Windows.** Під час натискання основної клавіші затиснуті модифікатори мають точно збігтися з налаштованими: ScrollLock із Shift — лише System peek key, ScrollLock із Ctrl не робить нічого і йде в App. Overlay ховається, коли відпущено основну клавішу; модифікатори при відпусканні не важать. Основну клавішу ковтаємо, лише коли вона спрацювала як Peek key чи System peek key, модифікатори не ковтаємо ніколи.
- **Клавішу на KDE не прив'язано** (діалог порталу скасовано). `install` сам викликає `BindShortcuts` до запуску встановленої копії, чекає на відповідь і пише в термінал фактичні клавіші або те, як прив'язати клавішу в System Settings → Shortcuts → Hotkey Overlay, але встановлення не скасовує. Запущена програма працює далі й пише попередження в лог. Клавішу, прив'язану пізніше, програма підхоплює без перезапуску (`ShortcutsChanged`); якщо це виявиться складним, вистачить перезапуску.

### 2.2. Що показується

- **Peek key, Cheat sheet знайдено** → Cheat sheet цього App.
- **Peek key, Cheat sheet не знайдено** → рядок «No cheat sheet for `<App id>`» і під ним System cheat sheet. App id — `exe · AUMID · заголовок` (Windows) або `desktop_file · resource_class · заголовок` (KDE).
- **Стан «немає App»** (робочий стіл, taskbar, оболонка Windows, `plasmashell`) → System cheat sheet без рядка App id.
- **System peek key** → System cheat sheet поточної ОС.
- **Дві System cheat sheet для однієї ОС** → загальне правило конфлікту: перемагає перший шлях відносно `cheat-sheets/` за алфавітом, у Overlay рядок помилки про конфлікт.
- **Помилки завантаження файлів** → рядок кольором `highlight` вгорі Overlay ([Де лежать Cheat sheet і Settings…](issues/12-file-locations-and-loading.md)).
- **System cheat sheet для поточної ОС немає** (файл видалено, або він невалідний і останньої валідної версії немає) → рядок помилки «No system cheat sheet for KDE» / «No system cheat sheet for Windows» у тому ж стилі, що й інші помилки. Вбудовану в бінарник System cheat sheet як запасний варіант не підставляємо.
- **Мова:** усе, що бачить людина (Overlay, лог, вивід `install`), лише англійською, без локалізації у v1.

Зіставлення App з Cheat sheet: точні ключі для кожної ОС плюс `title`, конкретніша Cheat sheet перемагає, серед рівних перемагає перший шлях за алфавітом ([ADR 0001](../../docs/adr/0001-cheat-sheet-format.md), [Як у v1 поводитися з App, які ідентифікатор не розрізняє…](issues/14-ambiguous-apps.md)). Дані про активне вікно: на KDE з KWin script ([KDE Plasma (Wayland): як дізнатися, який App зараз активний?](issues/02-kde-active-app.md)), на Windows з `SetWinEventHook` і AUMID ([Windows 11: утримання клавіші, активний App, Overlay…](issues/04-windows-platform.md)).

### 2.3. Вигляд і розміщення

- **Розкладка «половина на половину»:** Highlight угорі (удвічі більші, з довгим описом), решта Shortcut унизу колонками за Section. Переповнення: Highlight зменшуються не нижче базового розміру, решта відкидається з кінця з рядком «+N more». Обведення плюс тінь, три кольори ([Як має виглядати Overlay?](issues/06-overlay-look.md)).
- **Розміщення:** якщо моніторів два, Overlay на моніторі без активного вікна. Якщо монітор один, Overlay у ширшій вільній смузі збоку від вікна, а коли смуга вужча за `min_side_percent`, то поверх усього екрана ([Які клавіші будуть Peek key…](issues/08-peek-keys.md), розділ «Розміщення»; він заміняє рядок «Монітор» з тікета про вигляд).
- **Один буфер.** Overlay — одна поверхня: ядро віддає один RGBA-буфер на моніторі M у прямокутнику R, де R — найменший прямокутник, що охоплює весь вміст усередині області розміщення (монітора або смуги). Це заміняє «дві поверхні» з тікета про вигляд. Якщо вимірювання покажуть, що бюджет не виконується, буфер можна розділити: це внутрішня зміна.
- **Два монітори на KDE** реалізуються повністю: KWin script передає монітор активного вікна, поверхня створюється на потрібному `wl_output`, а логіку розміщення перевіряють unit-тести ядра. Вручну два монітори перевіряються лише на Windows (на KDE-десктопі монітор один).

## 3. Файли

- **Тека конфігурації:** `~/.config/hotkey-overlay/` / `%APPDATA%\HotkeyOverlay\` з `settings.yaml`, `cheat-sheets/` (рекурсивно) і `schema/`. Інший шлях задають через symlink або junction. Зміни підхоплює `notify`, невалідний файл замінюється своєю останньою валідною версією ([Де лежать Cheat sheet і Settings…](issues/12-file-locations-and-loading.md)).
- **Cheat sheet:** YAML + JSON Schema, одна на файл, `format: 1` ([Який формат…](issues/07-cheat-sheet-format.md), [ADR 0001](../../docs/adr/0001-cheat-sheet-format.md)).
- **Settings:** необов'язковий YAML, спільний для обох ОС ([Що зберігається в персональних налаштуваннях?](issues/10-personal-settings.md)).
- **Схеми й документи формату** генеруються з типів Rust (`schemars`), комітяться, тест стежить, щоб вони не застаріли. `install` кладе їх у `schema/`.
- **Лог:** stderr → `journalctl --user` на KDE, `%LOCALAPPDATA%\HotkeyOverlay\log.txt` на Windows.

## 4. Архітектура

[ADR 0002](../../docs/adr/0002-rust-core-and-platform-backends.md), [На якому стеку писати Hotkey Overlay?](issues/09-tech-stack.md)

- Cargo workspace: `core` без системних залежностей, `platform-kde`, `platform-windows`, один бінарник.
- Ядро — машина станів. На вхід отримує клавіші, зміну App, монітори і зміну файлів, на вихід віддає «показати цей буфер на моніторі M у прямокутнику R» або «сховати». Рендер: `cosmic-text` + `tiny-skia`, вбудований Inter.
- KDE: SCTK layer-shell (`overlay`, `namespace="utility"`, порожній input region) ([KDE Plasma (Wayland): як показати прозорий…](issues/03-kde-overlay-surface.md)), `ashpd`, `zbus`, вбудований KWin script.
- Windows: `windows-sys`, `WH_KEYBOARD_LL` на окремому потоці, layered-вікно.
- Подієве виконання, без опитування.

**Бюджет** (перевіряється з першого коду):

| | Межа |
|---|---|
| Пам'ять у простої | ≤ 40 МБ |
| Пам'ять із видимим Overlay | ≤ 100 МБ |
| Peek key → видимий кадр | ціль ≤ 100 мс, баг > 200 мс |
| CPU у простої | ~0 % |

## 5. Встановлення

[Як збирати, встановлювати, оновлювати й автозапускати…](issues/11-install-and-distribution.md)

- Бінарник встановлює себе сам: `install` / `uninstall` / `quit` / `--version`, вивід у термінал. App id `io.github.oleksiialieksieienko.HotkeyOverlay`.
- KDE: `~/.local/bin` + `.desktop` + `~/.config/autostart`. Windows: `%LOCALAPPDATA%\Programs\HotkeyOverlay\` + `HKCU\…\Run`.
- Windows-exe збирається з Linux (`x86_64-pc-windows-gnu`), GUI-типу, Per-Monitor V2, без підпису.
- Один екземпляр: новий заміняє старий. Оновлення — повторний `install`.
- **Позначка «з інтернету».** `install` на Windows видаляє потік `:Zone.Identifier` зі своєї копії в `%LOCALAPPDATA%\Programs\HotkeyOverlay\` (те саме, що `Unblock-File`) і пише про це рядок у термінал. Інакше перший автозапуск покаже діалог «Open File – Security Warning».

## 6. Відомі обмеження v1

- Над вікнами, запущеними від адміна на Windows, Peek key не працює.
- Програми в терміналі, які не ставлять заголовок, не розрізняються. Вебзастосунки без відмінного тексту в заголовку теж.
- Згорнутий або щойно запущений UWP-застосунок має App id `ApplicationFrameHost.exe`.
- AUMID PWA з Chrome залежить від теки профілю, тож для кількох профілів чи машин потрібно кілька рядків у `aumid`.
- Глобальні клавіші на KDE не працюють, коли у фокусі VM, віддалений робочий стіл або X11-App, що захопив клавіатуру.
- Символів поза Inter (`⌘`, емодзі) Overlay не покаже.
- Розміщення на двох моніторах на KDE вручну не перевірене.
- Після падіння програма не перезапускається сама.
- `keys` — вільний текст: `Meta` ↔ `Win` не перекладаються, нотація не перевіряється.

## 7. Критерії приймання з досліджень

### 7.1. «Трасуюча куля» на KDE

- Бюджет з розділу 4, виміряно: PSS у простої і під час показу, затримка до першого кадру (`wp_presentation` або `wl_surface.frame`).
- `namespace="utility"` прибирає анімацію появи й зникнення, інші ефекти за замовчуванням Overlay не чіпають.
- Overlay видно над повноекранною грою чи відео, фокус і ввід лишаються в App.
- Чи видно Overlay поверх заблокованого екрана (небажано, але нешкідливо).
- Ідентифікатори XWayland-застосунків (Blender, JetBrains, Steam) через KWin script.
- `evtest` на Keychron: перепризначені ScrollLock і Pause дають окремі натискання й відпускання.

**Обсяг «трасуючої кулі»:** портал GlobalShortcuts і утримання ScrollLock; KWin script з активним App; layer surface, що показує живим текстом App id поточного вікна (`cosmic-text` + `tiny-skia`, Inter); мінімальний `install` (копія бінарника, `.desktop`, запуск). Автозапуску, `uninstall`, одного екземпляра, Cheat sheet, Settings і розкладки ще немає.

### 7.2. Windows

Щодня Windows тестується у VM з Windows 11 на домашньому комп'ютері (KVM, virt-manager, `swtpm` + OVMF). Wine годиться лише як швидка перевірка, що exe запускається (`--version`): його hook і `GetForegroundWindow` бачать тільки вікна самого Wine.

**У VM** (приймання тікетів 9–11):
- утримання й тап Peek key і System peek key: у VM це F9 і Shift+F9 із Settings, бо ScrollLock перехоплює Hotkey Overlay на хості;
- App id і AUMID, PWA в Chrome і Edge (в Edge це не `MSEdge._crx_…`, а AUMID пакета, див. [31](issues/31-windows-active-app.md));
- класи вікон робочого столу й taskbar, що стає foreground-вікном, коли відкриті Start і пошук;
- стан Peek key, коли під час утримання фокус переходить на elevated-вікно, і Win+L під час утримання (страхувальний таймер);
- `install`, Run-ключ, `uninstall`, один екземпляр.

**На справжньому комп'ютері з Windows** — лише після тікета 11, одним сеансом приймання:
- логер `WH_KEYBOARD_LL` на вбудованій клавіатурі: ScrollLock і Shift+ScrollLock, тап і утримання;
- розміщення на двох справжніх моніторах;
- Overlay над exclusive fullscreen;
- exe, завантажений з інтернету: `install` знімає позначку «з інтернету», і автозапуск після перезавантаження проходить без діалогу.

### 7.3. Обидві ОС

- Відстеження змін бачить файли через symlink (KDE) і junction (Windows), атомарне збереження з редактора підхоплюється.
- Після збереження невалідного файлу з'являється рядок помилки, а в Overlay лишається остання валідна версія.

## 8. Попередня нарізка на тікети реалізації

Лише назви й порядок; самі тікети створюються вже після мапи. Тікети вертикальні: кожен закінчується тим, що на екрані видно щось нове. Спершу KDE до кінця, потім Windows, щоб не перемикатися між ОС посеред роботи. Ядро від цього не стає залежним від KDE: межу задає [ADR 0002](../../docs/adr/0002-rust-core-and-platform-backends.md).

**KDE**

1. «Трасуюча куля» на KDE: обсяг і критерії з розділу 7.1.
2. Cheat sheet з файлу: типи, схема (`schemars`), `cheat-sheet-format.md`, читання `cheat-sheets/`, зіставлення (`match`, `title`, пріоритет, конфлікти, «немає App»), System peek key, «No cheat sheet for …». Показ поки простим списком.
3. Вигляд Overlay: «половина на половину», Highlight, «+N more», обведення і тінь, кольори з Cheat sheet.
4. Settings, перечитування через `notify`, остання валідна версія, рядки помилок, лог; критерії 7.3 для KDE.
5. Перемикач і розміщення: `allow_toggle`, блокування екрана, правила моніторів і смуги, вибір `wl_output`.
6. Повний `install` на KDE: автозапуск, `uninstall`, `quit`, один екземпляр через D-Bus, `schema/` і `settings-format.md`, копіювання System cheat sheet, перевірка `BindShortcuts`.
7. System cheat sheet для KDE (зміст) і README для KDE (symlink, заголовки терміналів).

**Windows**

8. Тестове середовище: VM з Windows 11 вдома, спільна тека для exe, зібраного з Linux.
9. «Трасуюча куля» на Windows: `windows-gnu` + маніфест Per-Monitor V2, hook на окремому потоці, семантика комбінацій, App id з AUMID і «немає App», layered-вікно з буфером ядра, лог у файл.
10. Windows на рівні KDE: Settings і junction, перемикач, блокування екрана і страхувальний таймер, розміщення; критерії 7.3 для Windows.
11. Повний `install` на Windows: Run-ключ, зняття `Zone.Identifier`, `uninstall`, `quit`, один екземпляр через mutex, `AttachConsole`.
    - Після нього — сеанс приймання на справжньому комп'ютері з Windows (розділ 7.2).
12. System cheat sheet для Windows (зміст) і README для Windows (junction, ярлик у Startup-папці як запасний варіант).
