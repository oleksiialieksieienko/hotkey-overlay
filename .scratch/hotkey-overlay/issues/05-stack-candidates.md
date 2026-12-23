# Rust чи альтернативи: які є варіанти стеку для цього Overlay?

Type: research
Status: resolved
Blocked by: —

## Question

Користувач за замовчуванням хоче Rust. Чи є **серйозні** аргументи на користь іншого стеку для саме цього застосунку: дві платформи (Windows 11, KDE Plasma Wayland), фонова програма, яка мало важить, миттєвий показ тексту, без прав адміна?

Порівняти принаймні: Rust (власний код для кожної платформи за спільним ядром), C++/Qt 6 (LayerShellQt, KGlobalAccel), C#/.NET (Avalonia чи WinForms), Go. Electron і Tauri з WebView заздалегідь виключені через пам'ять.

Для кожного варіанта: пам'ять у простої, час показу, наскільки зручно на Wayland/KDE і на Windows, як розповсюджувати без прав адміна (один бінарник? runtime?), чи можна збирати Windows-бінарник з Linux, чи є готові бібліотеки для глобальних клавіш і оверлеїв на обох платформах. Окремо: чи є Rust-crate, що вже вирішує «прозоре прохідне вікно поверх усього» на обох платформах (winit, egui тощо) і чи підтримують вони layer-shell.

Тільки первинні джерела: документація проєктів, репозиторії.

Findings: гілка `research/stack-candidates`, файл `docs/research/stack-candidates.md`.

## Answer

**Серйозних аргументів проти Rust немає.** Деталі й джерела: гілка `research/stack-candidates`, файл `docs/research/stack-candidates.md` (коміт bb3496e).

- Готової кросплатформної бібліотеки для Overlay немає в жодній мові. На KDE потрібна layer-shell поверхня, а `winit`/`egui`/`Slint` її не підтримують (запити відкриті). Тому Overlay в будь-якому разі пишеться окремо для кожної платформи: Win32 через crate `windows` і SCTK `wlr_layer` на KDE. Ядро (Cheat sheet, вибір App, розкладка тексту) спільне. `gpui` не підходить: на Windows немає click-through, і це pre-1.0.
- Тільки Rust дає один `.exe` без runtime, зібраний з Linux: target `x86_64-pc-windows-gnu` (Tier 1), запасний шлях — `cargo-xwin`.
- C++/Qt 6 сильний лише на KDE (`LayerShellQt`, `KGlobalAccel`). На Windows доведеться везти DLL, і офіційного збирання з Linux немає.
- .NET відпадає: WinForms несумісний з AOT і trimming, AOT не збирає під іншу ОС, Avalonia на Linux працює через X11. Go відпадає: немає click-through і layer-shell, `x/hotkey` на Linux працює лише з X11.
- У первинних джерелах немає цифр пам'яті й часу показу. Їх треба виміряти на прототипі.
