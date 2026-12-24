# Гілки, CI і релізи

Погоджено 2026-12-23. Windows додано 2026-12-24 ([тікет 36](../hotkey-overlay/issues/36-windows-release-and-install-script.md)).

- **Репозиторій:** публічний, `oleksiialieksieienko/hotkey-overlay`. На GitHub лише `main` і `dev`. Гілки `research/*`, `prototype/*` і `task/*` лишаються локальними: вони містять стару історію, тож `git push --all` робити не можна.
- **`dev`:** уся робота, push напряму. На кожен push CI перевіряє форматування, clippy, тести, скрипти встановлення й release-збірки для Linux і Windows. Overlay перевіряється вручну з локальної збірки.
- **`main`:** лише через PR `dev → main` із зеленим CI, merge-комітом, не squash. Кожен merge — це реліз.
- **Версія:** піднімається в `Cargo.toml` у `dev`. PR з уже випущеною версією не проходить CI. Тег `vX.Y.Z` і GitHub Release створює CI.
- **Файли релізу:** `hotkey-overlay-linux-x86_64`, `hotkey-overlay-windows-x86_64.exe`, `.sha256` до кожного, `install.sh` та `install.ps1`. Збірка на Ubuntu 22.04, щоб бінарник для Linux не вимагав нової glibc; exe збирається на Ubuntu 26.04 через MinGW-w64 (потрібен binutils 2.44 або новіший) і не підписаний, а CI запускає його на Windows (`--version`), бо v0.3.0 вийшла з exe, що падав на старті. Dev-збірок не публікуємо.
- **`install.sh`:** перевіряє Linux x86_64, KDE Plasma 6.8+ і Wayland, завантажує останній реліз у тимчасову теку, звіряє SHA-256, запускає `install` і прибирає теку. Він же й оновлює. Версію xdg-desktop-portal не перевіряє: про проблему з порталом каже сам `install`.
- **`install.ps1`:** те саме для Windows однією командою `irm … | iex`: перевіряє Windows 11 і x86_64, завантажує останній реліз у тимчасову теку, звіряє SHA-256, запускає `install`, чекає на нього і прибирає теку. Має працювати у Windows PowerShell 5.1 і PowerShell 7, без прав адміна. Захисту Windows не обходить: не додає винятків у Defender і не радить цього.

Поза обсягом: пакети (AUR, Flatpak, winget, Scoop), підпис exe.
