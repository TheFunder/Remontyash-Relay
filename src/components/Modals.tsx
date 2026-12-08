import type { UpdateState } from "../types";
import { formatBytes } from "../lib/format";
import { ProgressBar } from "./ui";

export const ANNOUNCEMENT = {
  id: "v2.1.0",
  eyebrow: "ДОБРО ПОЖАЛОВАТЬ • V2.1.0",
  title: "Remontyash Relay v2.1.0",
  description:
    "Новое поколение интерфейса: нативный Tauri v2, чистый изумрудный WebGL2-фон, выраженное морозное стекло и полный контроль над сетью.",
  items: [
    "Чистый emerald-cyan fBm WebGL2-фон без грязного шума, снег строго под полупрозрачными стёклами карточек и плавные 60+ FPS волны.",
    "Маскот Рем из public/rem.png без обрезания сверху, переливающийся слог Rem и аккуратные правые тултипы сайдбара.",
    "Полный набор экранов: серверы и подписки, Zapret 2.0.0, трафик процессов, логи, обновления в 1 клик и быстрый автозапуск Windows.",
    "Секретная кнопка ✦ на главной открывает Block Blast, Змейку и калькулятор — с сохранением рекордов между запусками.",
  ],
  footer: "BUILD 2.1.0 • THEFUNDER",
};

export function AnnouncementModal({ onClose }: { onClose: () => void }) {
  return (
    <div className="modal-overlay" role="dialog" aria-modal="true" aria-label="Анонс обновления">
      <div className="modal-card w-[620px] max-w-full" style={{ padding: "30px 34px 26px" }}>
        <div className="text-[10.5px] font-mono uppercase tracking-[0.16em]" style={{ color: "var(--text-muted)" }}>
          {ANNOUNCEMENT.eyebrow}
        </div>
        <h2 className="font-display font-bold text-[25px] leading-tight mt-2" style={{ color: "var(--text-1)" }}>
          {ANNOUNCEMENT.title}
        </h2>
        <p className="text-[13.5px] leading-relaxed mt-2" style={{ color: "var(--text-2)" }}>
          {ANNOUNCEMENT.description}
        </p>
        <div className="flex flex-col gap-2 mt-5">
          {ANNOUNCEMENT.items.map((item) => (
            <div
              key={item}
              className="rounded-[14px] px-4 py-3 text-[12.5px] leading-relaxed"
              style={{ background: "var(--item)", color: "var(--text-1)" }}
            >
              {item}
            </div>
          ))}
        </div>
        <div className="flex items-center justify-between gap-4 mt-6">
          <div className="text-[10.5px] font-mono tracking-[0.08em]" style={{ color: "var(--text-footer)" }}>
            {ANNOUNCEMENT.footer}
          </div>
          <button type="button" className="btn btn-muted w-[112px] h-[40px]" onClick={onClose}>
            ОК
          </button>
        </div>
      </div>
    </div>
  );
}

export function UpdateReadyModal({
  state,
  version,
  onInstall,
  onLater,
}: {
  state: Extract<UpdateState, { Downloaded: unknown }>;
  version: string;
  onInstall: () => void;
  onLater: () => void;
}) {
  const tag = state.Downloaded.tag;
  const notes = state.Downloaded.notes?.trim() ?? "";
  return (
    <div className="modal-overlay" role="dialog" aria-modal="true" aria-label="Обновление готово">
      <div className="modal-card w-[452px] max-w-full" style={{ padding: 22 }}>
        <div className="text-[10.5px] font-mono tracking-[0.1em]" style={{ color: "var(--accent)" }}>
          ОБНОВЛЕНИЕ ГОТОВО К УСТАНОВКЕ
        </div>
        <h2 className="font-display font-semibold text-[19px] mt-1" style={{ color: "var(--text-1)" }}>
          Remontyash Relay {tag}
        </h2>
        <p className="text-[12.5px] mt-1" style={{ color: "var(--text-2)" }}>
          Текущая версия: v{version} → Новая: {tag}
        </p>
        {notes ? (
          <div
            className="rounded-[14px] p-3 mt-3 text-[12px] leading-relaxed max-h-[150px] overflow-y-auto scroll-thin"
            style={{ background: "var(--card-2)", color: "var(--text-2)" }}
          >
            {notes.slice(0, 600)}
          </div>
        ) : null}
        <div className="flex gap-2 mt-4">
          <button type="button" className="btn btn-accent h-[38px] flex-1" onClick={onInstall}>
            Установить обновление
          </button>
          <button type="button" className="btn btn-glass h-[38px] w-[100px]" onClick={onLater}>
            Позже
          </button>
        </div>
      </div>
    </div>
  );
}

export function UpdateInstallingModal({ state }: { state: Extract<UpdateState, { Installing: unknown }> }) {
  return (
    <div className="modal-overlay" role="dialog" aria-modal="true">
      <div className="modal-card w-[388px] max-w-full" style={{ padding: 22 }}>
        <div className="text-[10.5px] font-mono tracking-[0.1em]" style={{ color: "var(--accent)" }}>
          УСТАНОВКА ОБНОВЛЕНИЯ
        </div>
        <h2 className="font-display font-semibold text-[17.5px] mt-1.5" style={{ color: "var(--text-1)" }}>
          Запускаем установщик {state.Installing.tag}...
        </h2>
        <p className="text-[12.5px] mt-1" style={{ color: "var(--text-2)" }}>
          VPN и системный прокси безопасно отключаются перед обновлением.
        </p>
        <ProgressBar value={0.72} />
      </div>
    </div>
  );
}

export function UpdateBytes({ downloaded, total }: { downloaded: number; total: number }) {
  return (
    <span className="font-mono text-[11.5px]" style={{ color: "var(--text-2)" }}>
      {formatBytes(downloaded)}
      {total > 0 ? ` / ${formatBytes(total)}` : ""}
    </span>
  );
}
