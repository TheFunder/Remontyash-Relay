# Remontyash Relay — Technical Handoff (`v2.1.0`)

## 1. Архитектура проекта

Гибридный desktop-клиент для Windows (Rust + Tauri v2 + React/TypeScript/Tailwind CSS v4) в `C:\Users\vladi\Documents\RemontyashConnect-Clean`:

- **`crates/rc-core`** — ядро бизнес-логики, сетевого стека и системной интеграции Windows (`Citrus`, `Zapret 2.0.0`, подписки, телеметрия процессов, планировщик задач, автообновление, экстренная очистка TUN/прокси).
- **`src-tauri`** — нативный host Tauri v2 (`window-vibrancy` / Acrylic, системный трей, единичный экземпляр, проброс команд и live-снимков `UiSnapshot`).
- **`src/` (React 19 + TypeScript + Vite)** — Frosted Glass UI:
  - `components/Backdrop.tsx` — WebGL2 domain-warped fBm mesh-gradient на нижнем слое (`z-index: 0`).
  - `components/Snow.tsx` — многослойный снегопад и ~5-часовые сугробы на слое `z-index: 0` строго под карточками UI.
  - `components/Mascot.tsx` — статичный маскот Рем из `public/rem.png`, сидящий на переливающемся слоге `Rem` заголовка без обрезания сверху.
  - `components/Sidebar.tsx` & `components/ui.tsx` — левый сайдбар с иконкой обновлений `ArrowDownToLine` (`lucide-react`) и правыми тултипами (`tooltip-right`, `z-index: 50`).
  - `styles.css` — полупрозрачные Frosted Glass карточки (`backdrop-filter: blur(24px) saturate(165%)`, `rgba(18, 22, 29, 0.48)`, светлая рамка `0.14`, верхний блик `0.18`).
- **`build.py` и `installer/RemontyashRelay.iss`** — загрузка `citrus.exe`, `GeoIP.dat`, `GeoSite.dat`, `wintun.dll`, `Zapret 2.0.0`, сборка фронтенда и release-бинарника Tauri v2, компиляция установщика Inno Setup 6 (`RemontyashRelay-2.1.0-Setup-windows-x64.exe`).

---

## 2. Что уже сделано и проверено (`v2.1.0`)

- Убрана устаревшая приставка `-ALPHA`, версия выровнена в `2.1.0` (`Cargo.toml`, `package.json`, `src-tauri/tauri.conf.json`, `build.py`, `installer/RemontyashRelay.iss`, `Modals.tsx`, `api.ts`).
- Маскот Рем переведён на статичный `public/rem.png`, убрано обрезание сверху (`.page { overflow: visible }`), слог `Rem` переливается расширенным гармоничным градиентом.
- Правые тултипы сайдбара и стандартная иконка `ArrowDownToLine` (`lucide-react`) без смещения за левый край.
- Очищен fBm-шейдер и удалён грязный шум `.app-root::after`, снято перекрытие снега над интерфейсом, усилен эффект морозного стекла у `.glass` / `.glass-2`.

---

## 3. Следующие шаги

1. При необходимости заменить картинку маскота — достаточно подменить `public/rem.png` и пересобрать клиент.
2. Перед релизом следующей версии проверять `npm run build`, `cargo check --workspace --all-targets`, `cargo test --workspace` и `python build.py --no-zip`.
