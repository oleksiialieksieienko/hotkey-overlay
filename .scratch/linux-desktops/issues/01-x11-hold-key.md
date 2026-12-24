# X11: як відстежити утримання глобальної клавіші й не віддати її App?

Type: research
Status: claimed
Blocked by: —

## Question

Як на X11 без root отримати **і натискання, і відпускання** Peek key і System peek key, поки фокус в іншому App, так, щоб App клавішу не отримав?

З'ясувати:
- `XGrabKey` проти XInput2 (`XIGrabKeycode`, raw events): хто дає справжнє відпускання; автоповтор (`XkbSetDetectableAutoRepeat`, прапорець `KeyRepeat`); що діється з фокусом App під час утримання (пасивний grab стає активним: `FocusOut` / `NotifyGrab`, чи не закриває це меню й підказки).
- NumLock, CapsLock та інші модифікатори, комбінації на кшталт `Shift+ScrollLock`, окремий модифікатор як Peek key, зміна розкладки (кілька груп XKB) і гаряче підключення клавіатури (`MappingNotify`).
- ScrollLock: чи перемикається індикатор і стан; клавіші, вільні від системних сполучень Cinnamon.
- Конфлікт: клавішу вже захопив десктоп чи інша програма (`BadAccess`), інша програма тримає активний grab (меню, повноекранна гра, VM, екран блокування). Чи не лишиться Overlay на екрані, якщо відпускання загубилося.
- Чи однаково це працює в Cinnamon, Xfce, MATE, i3; чи дає щось власний API Cinnamon.
- Rust: `x11rb` без системних бібліотек (без `libxcb`, `libX11`), інтеграція з `calloop`.

Findings: гілка `research/x11-hold-key`, файл `docs/research/x11-hold-key.md`.
