import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { MinigameRecords } from "../types";
import { Icon } from "./Icons";
import { Nested } from "./ui";

type GameTab = "blast" | "snake" | "calc";

const TAB_META: Array<{ id: GameTab; label: string; width: number }> = [
  { id: "blast", label: "🎮  Блок Бласт", width: 560 },
  { id: "snake", label: "🐍  Змейка", width: 500 },
  { id: "calc", label: "🧮  Калькулятор", width: 340 },
];

export function MinigamesModal({
  open,
  onClose,
  records,
  onRecords,
}: {
  open: boolean;
  onClose: () => void;
  records: MinigameRecords;
  onRecords: (next: MinigameRecords) => void;
}) {
  const [tab, setTab] = useState<GameTab>("blast");

  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;
  const width = TAB_META.find((t) => t.id === tab)?.width ?? 560;

  return (
    <div
      className="modal-overlay"
      role="dialog"
      aria-modal="true"
      aria-label="Мини-игры и инструменты"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        className="modal-card"
        style={{ width, maxWidth: "calc(100vw - 48px)", padding: 20 }}
      >
        <div className="flex items-center gap-2 mb-4">
          <div className="flex-1 min-w-0">
            <div className="font-display font-semibold text-[16px]" style={{ color: "var(--text-1)" }}>
              Мини-игры и инструменты
            </div>
            <div className="text-[10.5px] font-mono uppercase tracking-[0.12em]" style={{ color: "var(--text-muted)" }}>
              fun edition
            </div>
          </div>
          <button type="button" className="gear-btn" onClick={onClose} aria-label="Закрыть">
            <Icon name="x" size={16} />
          </button>
        </div>

        <div className="pill-switch w-full mb-3">
          {TAB_META.map((item) => (
            <button
              key={item.id}
              type="button"
              className={`pill-option flex-1 ${tab === item.id ? "active" : ""}`}
              onClick={() => setTab(item.id)}
            >
              {item.label}
            </button>
          ))}
        </div>

        {tab === "blast" ? <BlockBlast records={records} onRecords={onRecords} /> : null}
        {tab === "snake" ? <SnakeGame records={records} onRecords={onRecords} /> : null}
        {tab === "calc" ? <Calculator /> : null}
      </div>
    </div>
  );
}

/* ------------------------------------------------------------------ */
/* Block Blast                                                         */
/* ------------------------------------------------------------------ */

type Cell = number | null;
type Piece = { cells: Array<[number, number]>; color: string; id: number };

const BB_SHAPES: Array<Array<[number, number]>> = [
  [[0, 0]],
  [[0, 0], [0, 1]],
  [[0, 0], [1, 0]],
  [[0, 0], [0, 1], [0, 2]],
  [[0, 0], [1, 0], [2, 0]],
  [[0, 0], [0, 1], [0, 2], [0, 3]],
  [[0, 0], [1, 0], [2, 0], [3, 0]],
  [[0, 0], [0, 1], [1, 0], [1, 1]],
  [[0, 0], [0, 1], [0, 2], [1, 0], [1, 1], [1, 2], [2, 0], [2, 1], [2, 2]],
  [[0, 0], [1, 0], [1, 1]],
  [[0, 0], [0, 1], [1, 0]],
  [[0, 0], [1, 0], [2, 0], [2, 1]],
  [[0, 1], [1, 1], [2, 1], [2, 0]],
  [[0, 0], [0, 1], [0, 2], [1, 1]],
  [[0, 0], [0, 1], [1, 1], [1, 2]],
  [[0, 1], [0, 2], [1, 0], [1, 1]],
];

const BB_COLORS = ["#10b981", "#38bdf8", "#a78bfa", "#fbbf24", "#f472b6", "#34d399"];
const EMPTY_GRID = (): Cell[][] => Array.from({ length: 8 }, () => Array<Cell>(8).fill(null));

let pieceSeq = 0;
function makePiece(): Piece {
  pieceSeq += 1;
  return {
    cells: BB_SHAPES[Math.floor(Math.random() * BB_SHAPES.length)],
    color: BB_COLORS[Math.floor(Math.random() * BB_COLORS.length)],
    id: pieceSeq,
  };
}

function canPlace(grid: Cell[][], piece: Piece, r0: number, c0: number): boolean {
  for (const [dr, dc] of piece.cells) {
    const r = r0 + dr;
    const c = c0 + dc;
    if (r < 0 || r > 7 || c < 0 || c > 7) return false;
    if (grid[r][c] !== null) return false;
  }
  return true;
}

function anyMove(grid: Cell[][], tray: Array<Piece | null>): boolean {
  for (const piece of tray) {
    if (!piece) continue;
    for (let r = 0; r < 8; r += 1) {
      for (let c = 0; c < 8; c += 1) {
        if (canPlace(grid, piece, r, c)) return true;
      }
    }
  }
  return false;
}

function BlockBlast({
  records,
  onRecords,
}: {
  records: MinigameRecords;
  onRecords: (next: MinigameRecords) => void;
}) {
  const [grid, setGrid] = useState<Cell[][]>(EMPTY_GRID);
  const [tray, setTray] = useState<Array<Piece | null>>(() => [makePiece(), makePiece(), makePiece()]);
  const [selected, setSelected] = useState<number | null>(null);
  const [score, setScore] = useState(0);
  const [gameOver, setGameOver] = useState(false);
  const [flash, setFlash] = useState<{ rows: boolean[]; cols: boolean[] } | null>(null);
  const [hover, setHover] = useState<{ r: number; c: number } | null>(null);

  const reset = useCallback(() => {
    setGrid(EMPTY_GRID());
    setTray([makePiece(), makePiece(), makePiece()]);
    setSelected(null);
    setScore(0);
    setGameOver(false);
    setFlash(null);
    setHover(null);
  }, []);

  const refill = useCallback((nextTray: Array<Piece | null>, nextGrid: Cell[][], nextScore: number) => {
    if (nextTray.every((p) => p === null)) {
      const fresh = [makePiece(), makePiece(), makePiece()];
      setTray(fresh);
      setSelected(null);
      if (!anyMove(nextGrid, fresh)) setGameOver(true);
    } else if (!anyMove(nextGrid, nextTray)) {
      setGameOver(true);
    }
    if (nextScore > records.block_blast_best) {
      onRecords({ ...records, block_blast_best: nextScore });
    }
  }, [onRecords, records]);

  const place = (r0: number, c0: number) => {
    if (selected === null || gameOver) return;
    const piece = tray[selected];
    if (!piece || !canPlace(grid, piece, r0, c0)) return;

    const next = grid.map((row) => row.slice());
    for (const [dr, dc] of piece.cells) {
      next[r0 + dr][c0 + dc] = BB_COLORS.indexOf(piece.color);
    }

    const fullRows = next.map((row) => row.every((cell) => cell !== null));
    const fullCols = Array.from({ length: 8 }, (_, c) => next.every((row) => row[c] !== null));
    const lines = fullRows.filter(Boolean).length + fullCols.filter(Boolean).length;
    for (let r = 0; r < 8; r += 1) {
      for (let c = 0; c < 8; c += 1) {
        if (fullRows[r] || fullCols[c]) next[r][c] = null;
      }
    }

    const nextScore = score + piece.cells.length + lines * lines * 10;
    const nextTray = tray.slice();
    nextTray[selected] = null;

    setGrid(next);
    setTray(nextTray);
    setScore(nextScore);
    setSelected(null);
    setHover(null);
    if (lines > 0) {
      setFlash({ rows: fullRows, cols: fullCols });
      window.setTimeout(() => setFlash(null), 420);
    }
    refill(nextTray, next, nextScore);
  };

  const previewCells = useMemo(() => {
    if (selected === null || !hover) return new Set<string>();
    const piece = tray[selected];
    if (!piece) return new Set<string>();
    const out = new Set<string>();
    for (const [dr, dc] of piece.cells) out.add(`${hover.r + dr}:${hover.c + dc}`);
    return out;
  }, [selected, hover, tray]);

  const previewValid = useMemo(() => {
    if (selected === null || !hover) return false;
    const piece = tray[selected];
    return piece ? canPlace(grid, piece, hover.r, hover.c) : false;
  }, [selected, hover, grid, tray]);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center justify-between gap-3">
        <div className="font-mono text-[12px]" style={{ color: "var(--text-1)" }}>
          Счёт: {score}
        </div>
        <div className="mini-chip">Рекорд: {Math.max(records.block_blast_best, score)}</div>
      </div>

      <div className="flex gap-4 items-start">
        <div
          className="grid shrink-0"
          style={{
            gridTemplateColumns: "repeat(8, 1fr)",
            gap: 4,
            padding: 8,
            borderRadius: 16,
            background: "var(--item)",
            width: 344,
          }}
          onMouseLeave={() => setHover(null)}
        >
          {grid.map((row, r) =>
            row.map((cell, c) => {
              const key = `${r}:${c}`;
              const isPreview = previewCells.has(key);
              const filled = cell !== null;
              const flashing = flash && (flash.rows[r] || flash.cols[c]);
              return (
                <div
                  key={key}
                  onMouseEnter={() => setHover({ r, c })}
                  onClick={() => place(r, c)}
                  style={{
                    aspectRatio: "1",
                    borderRadius: 6,
                    background: filled
                      ? BB_COLORS[cell]
                      : isPreview
                        ? previewValid
                          ? "rgba(52,211,153,.42)"
                          : "rgba(248,113,113,.3)"
                        : "var(--card-2)",
                    boxShadow: filled
                      ? "inset 0 1px 0 rgba(255,255,255,.28), inset 0 -2px 0 rgba(0,0,0,.2)"
                      : "inset 0 1px 0 rgba(255,255,255,.04)",
                    transition: "background 90ms ease",
                    cursor: selected !== null ? "pointer" : "default",
                    opacity: flashing ? 0.35 : 1,
                  }}
                />
              );
            }),
          )}
        </div>

        <div className="flex flex-col gap-2 flex-1 min-w-0">
          <div className="section-label">Фигуры</div>
          {tray.map((piece, slot) => (
            <button
              key={piece ? piece.id : `used-${slot}`}
              type="button"
              disabled={!piece || gameOver}
              onClick={() => setSelected(selected === slot ? null : slot)}
              style={{
                border: selected === slot ? "1px solid var(--accent)" : "1px solid transparent",
                background: selected === slot ? "var(--accent-soft)" : "var(--card-2)",
                borderRadius: 12,
                minHeight: 68,
                display: "grid",
                placeItems: "center",
                padding: 8,
                opacity: piece ? 1 : 0.3,
              }}
            >
              {piece ? <PiecePreview piece={piece} /> : <span className="mini-chip">использовано</span>}
            </button>
          ))}
          {gameOver ? (
            <div
              className="rounded-[12px] p-2 text-center"
              style={{ background: "var(--accent-soft)", color: "var(--warn)" }}
            >
              <div className="text-[12px] font-semibold">Игра окончена!</div>
              <div className="text-[10.5px] mt-0.5" style={{ color: "var(--text-muted)" }}>
                Нет доступных ходов
              </div>
              <button type="button" className="btn btn-accent h-[30px] w-full mt-2" onClick={reset}>
                Играть снова
              </button>
            </div>
          ) : (
            <div className="text-[10.5px] leading-snug" style={{ color: "var(--text-muted)" }}>
              Выбери фигуру и кликни по полю, чтобы поставить её.
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function PiecePreview({ piece }: { piece: Piece }) {
  const rows = Math.max(...piece.cells.map(([r]) => r)) + 1;
  const cols = Math.max(...piece.cells.map(([, c]) => c)) + 1;
  const filled = new Set(piece.cells.map(([r, c]) => `${r}:${c}`));
  const size = Math.min(15, Math.floor(46 / Math.max(rows, cols)));
  return (
    <div className="grid" style={{ gridTemplateColumns: `repeat(${cols}, ${size}px)`, gap: 2 }}>
      {Array.from({ length: rows * cols }, (_, i) => {
        const r = Math.floor(i / cols);
        const c = i % cols;
        const on = filled.has(`${r}:${c}`);
        return (
          <div
            key={i}
            style={{
              width: size,
              height: size,
              borderRadius: 3,
              background: on ? piece.color : "transparent",
              boxShadow: on ? "inset 0 1px 0 rgba(255,255,255,.3)" : "none",
            }}
          />
        );
      })}
    </div>
  );
}

/* ------------------------------------------------------------------ */
/* Snake                                                               */
/* ------------------------------------------------------------------ */

type Dir = "up" | "down" | "left" | "right";
const SNAKE_GRID = 18;

function SnakeGame({
  records,
  onRecords,
}: {
  records: MinigameRecords;
  onRecords: (next: MinigameRecords) => void;
}) {
  const [snake, setSnake] = useState<Array<[number, number]>>([[9, 9], [9, 10], [9, 11]]);
  const [food, setFood] = useState<[number, number]>([4, 4]);
  const [score, setScore] = useState(0);
  const [state, setState] = useState<"idle" | "running" | "over">("idle");
  const dirRef = useRef<Dir>("up");
  const queuedRef = useRef<Dir>("up");

  const reset = useCallback(() => {
    setSnake([[9, 9], [9, 10], [9, 11]]);
    setScore(0);
    setState("idle");
    dirRef.current = "up";
    queuedRef.current = "up";
    setFood(randomFood([[9, 9], [9, 10], [9, 11]]));
  }, []);

  const turn = useCallback((next: Dir) => {
    const opposite: Record<Dir, Dir> = { up: "down", down: "up", left: "right", right: "left" };
    if (opposite[dirRef.current] === next) return;
    queuedRef.current = next;
    setState((prev) => (prev === "idle" ? "running" : prev));
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const key = event.key.toLowerCase();
      if (["arrowup", "w", "arrowdown", "s", "arrowleft", "a", "arrowright", "d"].includes(key)) {
        event.preventDefault();
        if (key === "arrowup" || key === "w") turn("up");
        if (key === "arrowdown" || key === "s") turn("down");
        if (key === "arrowleft" || key === "a") turn("left");
        if (key === "arrowright" || key === "d") turn("right");
      }
      if (key === " " && state === "over") reset();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [turn, reset, state]);

  useEffect(() => {
    if (state !== "running") return;
    const step = (0.155 - (score / 10) * 0.004) * 1000;
    const timer = window.setInterval(() => {
      dirRef.current = queuedRef.current;
      setSnake((prev) => {
        const dir = dirRef.current;
        const [hx, hy] = prev[0];
        const dx = dir === "left" ? -1 : dir === "right" ? 1 : 0;
        const dy = dir === "up" ? -1 : dir === "down" ? 1 : 0;
        const nx = hx + dx;
        const ny = hy + dy;
        if (nx < 0 || ny < 0 || nx >= SNAKE_GRID || ny >= SNAKE_GRID) {
          setState("over");
          return prev;
        }
        if (prev.some(([x, y]) => x === nx && y === ny)) {
          setState("over");
          return prev;
        }
        const next: Array<[number, number]> = [[nx, ny], ...prev];
        const ate = nx === food[0] && ny === food[1];
        if (ate) {
          setScore((s) => {
            const ns = s + 10;
            if (ns > records.snake_best) onRecords({ ...records, snake_best: ns });
            return ns;
          });
          setFood(randomFood(next));
        } else {
          next.pop();
        }
        return next;
      });
    }, Math.max(70, step));
    return () => window.clearInterval(timer);
  }, [state, score, food, records, onRecords]);

  const cells = useMemo(() => {
    const out: Array<{ x: number; y: number; kind: "snake" | "head" | "food" }> = [];
    snake.forEach(([x, y], i) => out.push({ x, y, kind: i === 0 ? "head" : "snake" }));
    out.push({ x: food[0], y: food[1], kind: "food" });
    return out;
  }, [snake, food]);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center justify-between gap-3">
        <div className="font-mono text-[12px]" style={{ color: "var(--text-1)" }}>
          Счёт: {score}
        </div>
        <div className="mini-chip">Рекорд: {Math.max(records.snake_best, score)}</div>
      </div>

      <div className="relative mx-auto" style={{ width: "min(100%, 396px)" }}>
        <div
          className="grid aspect-square w-full"
          style={{
            gridTemplateColumns: `repeat(${SNAKE_GRID}, 1fr)`,
            gap: 2,
            padding: 8,
            borderRadius: 16,
            background: "var(--item)",
          }}
        >
          {Array.from({ length: SNAKE_GRID * SNAKE_GRID }, (_, i) => {
            const x = i % SNAKE_GRID;
            const y = Math.floor(i / SNAKE_GRID);
            const cell = cells.find((c) => c.x === x && c.y === y);
            return (
              <div
                key={i}
                style={{
                  borderRadius: 3,
                  background:
                    cell?.kind === "head"
                      ? "var(--accent-dot)"
                      : cell?.kind === "snake"
                        ? "var(--accent)"
                        : cell?.kind === "food"
                          ? "var(--warn)"
                          : "rgba(255,255,255,.035)",
                  boxShadow:
                    cell?.kind === "head" || cell?.kind === "food"
                      ? "0 0 8px currentColor"
                      : undefined,
                }}
              />
            );
          })}
        </div>
        {state !== "running" ? (
          <div className="absolute inset-0 grid place-items-center rounded-[16px]" style={{ background: "rgba(8,10,14,.62)", backdropFilter: "blur(4px)" }}>
            <div className="text-center px-4">
              <div className="font-display font-semibold text-[17px]" style={{ color: "var(--text-1)" }}>
                {state === "over" ? "Game Over" : "Змейка"}
              </div>
              <div className="text-[11.5px] mt-1 mb-2" style={{ color: "var(--text-2)" }}>
                {state === "over" ? `Счёт: ${score}` : "Стрелки или WASD — начать"}
              </div>
              <button type="button" className="btn btn-accent h-[32px]" onClick={state === "over" ? reset : () => setState("running")}>
                {state === "over" ? "Играть снова" : "Начать"}
              </button>
            </div>
          </div>
        ) : null}
      </div>
      <div className="text-[10.5px] text-center" style={{ color: "var(--text-muted)" }}>
        Скорость растёт вместе со счётом. Enter / пробел — рестарт после поражения.
      </div>
    </div>
  );
}

function randomFood(snake: Array<[number, number]>): [number, number] {
  const taken = new Set(snake.map(([x, y]) => `${x}:${y}`));
  for (let tries = 0; tries < 400; tries += 1) {
    const x = Math.floor(Math.random() * SNAKE_GRID);
    const y = Math.floor(Math.random() * SNAKE_GRID);
    if (!taken.has(`${x}:${y}`)) return [x, y];
  }
  return [0, 0];
}

/* ------------------------------------------------------------------ */
/* Calculator                                                          */
/* ------------------------------------------------------------------ */

type CalcOp = "add" | "sub" | "mul" | "div";

function formatCalc(value: number): string {
  if (!Number.isFinite(value)) return "Ошибка";
  const rounded = Math.round(value * 1e10) / 1e10;
  return rounded.toFixed(10).replace(/\.?0+$/, "") || "0";
}

function evalOp(a: number, b: number, op: CalcOp): number | null {
  if (op === "add") return a + b;
  if (op === "sub") return a - b;
  if (op === "mul") return a * b;
  if (b === 0) return null;
  return a / b;
}

const OP_SYMBOL: Record<CalcOp, string> = { add: "+", sub: "−", mul: "×", div: "÷" };

function Calculator() {
  const [display, setDisplay] = useState("0");
  const [history, setHistory] = useState("");
  const [acc, setAcc] = useState<number | null>(null);
  const [op, setOp] = useState<CalcOp | null>(null);
  const [resetNext, setResetNext] = useState(false);
  const displayRef = useRef(display);
  displayRef.current = display;

  const clear = () => {
    setDisplay("0");
    setHistory("");
    setAcc(null);
    setOp(null);
    setResetNext(false);
  };

  const digit = (d: string) => {
    setDisplay((prev) => {
      if (resetNext || prev === "0" || prev === "Ошибка") {
        setResetNext(false);
        return d;
      }
      return prev.length < 16 ? prev + d : prev;
    });
  };

  const dot = () => {
    setDisplay((prev) => {
      if (resetNext || prev === "Ошибка") {
        setResetNext(false);
        return "0.";
      }
      return prev.includes(".") ? prev : `${prev}.`;
    });
  };

  const backspace = () => {
    if (resetNext || display === "Ошибка") {
      setDisplay("0");
      setResetNext(false);
      return;
    }
    setDisplay((prev) => (prev.length <= 1 ? "0" : prev.slice(0, -1)));
  };

  const toggleSign = () => {
    const v = Number.parseFloat(display);
    if (Number.isFinite(v)) setDisplay(formatCalc(-v));
  };

  const percent = () => {
    const v = Number.parseFloat(display);
    if (Number.isFinite(v)) setDisplay(formatCalc(v / 100));
  };

  const applyOp = (next: CalcOp) => {
    const cur = Number.parseFloat(display) || 0;
    if (acc !== null && op) {
      if (!resetNext) {
        const res = evalOp(acc, cur, op);
        if (res === null) {
          setDisplay("Ошибка");
          setAcc(null);
          setOp(null);
          setResetNext(true);
          return;
        }
        setAcc(res);
        setDisplay(formatCalc(res));
        setHistory(`${formatCalc(res)} ${OP_SYMBOL[next]}`);
      } else {
        setHistory(`${formatCalc(acc)} ${OP_SYMBOL[next]}`);
      }
    } else {
      setAcc(cur);
      setHistory(`${formatCalc(cur)} ${OP_SYMBOL[next]}`);
    }
    setOp(next);
    setResetNext(true);
  };

  const equals = () => {
    const cur = Number.parseFloat(display) || 0;
    if (acc === null || !op) return;
    setHistory(`${formatCalc(acc)} ${OP_SYMBOL[op]} ${formatCalc(cur)} =`);
    const res = evalOp(acc, cur, op);
    if (res === null) {
      setDisplay("Ошибка");
    } else {
      setDisplay(formatCalc(res));
    }
    setAcc(null);
    setOp(null);
    setResetNext(true);
  };

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const key = event.key;
      if (/^[0-9]$/.test(key)) {
        event.preventDefault();
        digit(key);
      } else if (key === "." || key === ",") {
        event.preventDefault();
        dot();
      } else if (key === "+") applyOp("add");
      else if (key === "-") applyOp("sub");
      else if (key === "*") applyOp("mul");
      else if (key === "/") applyOp("div");
      else if (key === "%") percent();
      else if (key === "=" || key === "Enter") {
        event.preventDefault();
        equals();
      } else if (key === "Backspace") {
        event.preventDefault();
        backspace();
      } else if (key === "Delete" || key === "Escape") clear();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const rows: Array<Array<{ label: string; action: () => void; accent?: boolean }>> = [
    [
      { label: "C", action: clear },
      { label: "⌫", action: backspace },
      { label: "%", action: percent },
      { label: "÷", action: () => applyOp("div") },
    ],
    [
      { label: "7", action: () => digit("7") },
      { label: "8", action: () => digit("8") },
      { label: "9", action: () => digit("9") },
      { label: "×", action: () => applyOp("mul") },
    ],
    [
      { label: "4", action: () => digit("4") },
      { label: "5", action: () => digit("5") },
      { label: "6", action: () => digit("6") },
      { label: "−", action: () => applyOp("sub") },
    ],
    [
      { label: "1", action: () => digit("1") },
      { label: "2", action: () => digit("2") },
      { label: "3", action: () => digit("3") },
      { label: "+", action: () => applyOp("add") },
    ],
    [
      { label: "+/-", action: toggleSign },
      { label: "0", action: () => digit("0") },
      { label: ".", action: dot },
      { label: "=", action: equals, accent: true },
    ],
  ];

  return (
    <div className="flex flex-col gap-3">
      <Nested radius={16} style={{ padding: "12px 14px" }}>
        <div className="text-right font-mono text-[11.5px] min-h-[15px]" style={{ color: "var(--text-muted)" }}>
          {history || " "}
        </div>
        <div className="text-right font-mono font-bold text-[26px] leading-tight truncate" style={{ color: "var(--text-1)" }}>
          {display}
        </div>
      </Nested>
      <div className="grid grid-cols-4 gap-2">
        {rows.flat().map((key) => (
          <button
            key={key.label}
            type="button"
            className={`calc-key ${key.accent ? "accent" : ""}`}
            onClick={key.action}
          >
            {key.label}
          </button>
        ))}
      </div>
    </div>
  );
}
