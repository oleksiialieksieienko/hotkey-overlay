# 16: Утримання ScrollLock на KDE показує зашитий текст

Status: ready-for-human
Blocked by: —

## What to build

Перший код проєкту. Поки людина утримує ScrollLock на KDE Plasma (Wayland), поверх екрана видно зашитий текст, а після відпускання він зникає. Текст малює ядро, а платформа KDE лише показує готовий буфер. Від цього тікета залежать усі наступні: тут з'являються Cargo workspace (`core` без системних залежностей, `platform-kde`, один бінарник), машина станів ядра і рендер.

Рішення: [spec.md](../spec.md) розділи 2.1, 4, 7.1; [ADR 0002](../../../docs/adr/0002-rust-core-and-platform-backends.md); [KDE: утримання клавіші](01-kde-hold-key.md); [KDE: прозора поверхня](03-kde-overlay-surface.md).

## Acceptance criteria

- [x] Workspace з крейтами `core`, `platform-kde` і бінарником `hotkey-overlay`. `core` не тягне системних залежностей.
- [x] Ядро — машина станів: на вхід натискання й відпускання Peek key, на вихід «показати RGBA-буфер на моніторі M у прямокутнику R» або «сховати». Логіка покрита unit-тестами без вікон.
- [x] Peek key прив'язується через портал GlobalShortcuts (побажання — ScrollLock). Утримання показує текст, відпускання ховає, App клавішу не бачить.
- [x] Поверхня: layer-shell, шар `overlay`, `namespace="utility"`, порожній input region, прозорий фон. Текст малюють `cosmic-text` + `tiny-skia` вбудованим Inter.
- [x] Виконання подієве, без опитування; CPU у простої ~0 %.
- [x] Лог у stderr (попередження й помилки), `--verbose` вмикає детальний. Усе англійською.
- [ ] Перевірено вручну й записано в `## Comments`:
  - `namespace="utility"` прибирає анімацію появи й зникнення, інші ефекти Overlay не чіпають;
  - Overlay видно над повноекранною грою чи відео, фокус і ввід лишаються в App;
  - чи видно Overlay поверх заблокованого екрана;
  - `evtest` на Keychron: перепризначені ScrollLock і Pause дають окремі натискання й відпускання.

## Comments

### 2026-12-21: код готовий, ручні перевірки чекають людини

Зроблено: workspace `crates/core` (пакет `hotkey-overlay-core`, бо назва `core` зайнята стандартною бібліотекою Rust), `crates/platform-kde`, бінарник `crates/hotkey-overlay`. Ядро — `Core::handle(Event) -> Option<Command>`, 14 unit-тестів без вікон. KDE: один потік, `calloop` + SCTK layer-shell, портал через `ashpd` на однопотоковому executor `calloop` (без tokio). Inter Regular вбудований (`crates/core/assets/fonts`, OFL).

Пункти з галочками перевірено кодом і тестами. Що відкрито:

- Обведення тексту поки зроблене зсунутими копіями: так текст читається на будь-якому фоні. Векторне обведення й тінь (ADR 0002) переходять у тікет 21.
- Масштаб цілий (`wl_output.scale` + `set_buffer_scale`). При дробовому масштабі текст трохи м'якший; viewporter і fractional-scale — разом із виглядом.
- Перший екземпляр за чотири секунди запуску на KDE 6.8.4 бачить монітор (3440×1440) і падає на `register_host_app`: порталу потрібен `.desktop`-файл. Його ставитиме `install` (тікет 18); шаблон лежить у `crates/platform-kde/assets/`.

Щоб перевірити вручну до тікета 18:

```sh
cargo build --release
cp crates/platform-kde/assets/io.github.oleksiialieksieienko.HotkeyOverlay.desktop ~/.local/share/applications/
target/release/hotkey-overlay --verbose
```

Під час першого запуску з'явиться діалог порталу з ScrollLock. `--verbose` пише затримку від натискання до коміту буфера і до першого кадру.

Ручні перевірки (ще не виконані):
- [ ] `namespace="utility"` прибирає анімацію появи й зникнення, інші ефекти Overlay не чіпають;
- [ ] Overlay видно над повноекранною грою чи відео, фокус і ввід лишаються в App;
- [ ] чи видно Overlay поверх заблокованого екрана;
- [ ] `evtest` на Keychron: перепризначені ScrollLock і Pause дають окремі натискання й відпускання.
