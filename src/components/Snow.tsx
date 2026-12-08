import { useEffect, useRef } from "react";

interface SnowProps {
  enabled: boolean;
  dark: boolean;
  paused: boolean;
  resetToken: number;
}

type Layer = "far" | "mid" | "near";

interface Flake {
  nx: number;
  ny: number;
  layer: Layer;
  radius: number;
  fallSpeed: number;
  swayAmp: number;
  swayFreq: number;
  phase: number;
  spin: number;
  spinSpeed: number;
  crystal: boolean;
  alpha: number;
  driftWeight: number;
}

const POOL_SIZE = 220;
const DRIFT_BINS = 360;
const RENDER_SAMPLES = 180;
const MAX_DRIFT_PX = 122;
const TARGET_ACCUM_SECONDS = 18_000;
const TAU = Math.PI * 2;

function mulberry32(seed: number) {
  let a = seed >>> 0;
  return () => {
    a += 0x6d2b79f5;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function spawnFlake(rand: () => number, layer: Layer, refH: number): Flake {
  const r = rand();
  const s = rand();
  let radius: number;
  let speed: number;
  let sway: number;
  let swayFreq: number;
  let alpha: number;
  let weight: number;
  let crystal = false;
  if (layer === "far") {
    radius = 0.95 + r * 0.9;
    speed = 19 + s * 15;
    sway = 4.5 + rand() * 6.5;
    swayFreq = 0.65 + rand() * 0.55;
    alpha = 55 + Math.floor(rand() * 52);
    weight = 0.35;
  } else if (layer === "mid") {
    radius = 1.85 + r * 1.35;
    speed = 36 + s * 26;
    sway = 9.5 + rand() * 11.5;
    swayFreq = 0.85 + rand() * 0.75;
    alpha = 115 + Math.floor(rand() * 68);
    weight = 0.75;
  } else {
    crystal = rand() > 0.42;
    radius = crystal ? 3.6 + r * 2.4 : 2.9 + r * 1.9;
    speed = 60 + s * 44;
    sway = 14 + rand() * 15;
    swayFreq = 1.05 + rand() * 0.85;
    alpha = 158 + Math.floor(rand() * 76);
    weight = 1.15;
  }
  return {
    nx: rand(),
    ny: -(radius / Math.max(refH, 640)) - rand() * 0.035,
    layer,
    radius,
    fallSpeed: speed,
    swayAmp: sway,
    swayFreq,
    phase: rand() * TAU,
    spin: rand() * TAU,
    spinSpeed: (rand() >= 0.5 ? 1 : -1) * (0.45 + rand() * 0.95),
    crystal,
    alpha,
    driftWeight: weight,
  };
}

export function Snow({ enabled, dark, paused, resetToken }: SnowProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const enabledRef = useRef(enabled);
  const darkRef = useRef(dark);
  const pausedRef = useRef(paused);
  const resetRef = useRef(resetToken);
  const engineRef = useRef<SnowEngine | null>(null);
  const wakeRef = useRef<() => void>(() => {});

  enabledRef.current = enabled;
  darkRef.current = dark;
  pausedRef.current = paused;

  useEffect(() => {
    if (resetRef.current !== resetToken) {
      resetRef.current = resetToken;
      engineRef.current?.drifts.fill(0);
      if (engineRef.current) engineRef.current.lastDrawState = "";
    }
  }, [resetToken]);

  useEffect(() => {
    wakeRef.current();
  }, [paused, enabled, dark, resetToken]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d", { alpha: true });
    if (!ctx) return;

    const rand = mulberry32(0x5eedf00d);
    const flakes: Flake[] = [];
    for (let i = 0; i < POOL_SIZE; i += 1) {
      const layer: Layer = i < 95 ? "far" : i < 175 ? "mid" : "near";
      const flake = spawnFlake(rand, layer, 700);
      flake.nx = rand();
      flake.ny = rand();
      flakes.push(flake);
    }

    const engine: SnowEngine = {
      flakes,
      drifts: new Float32Array(DRIFT_BINS),
      elapsed: 0,
      stormIntensity: 0.15,
      windVx: 8,
      lastDrawState: "",
    };
    engineRef.current = engine;

    let raf = 0;
    let last = 0;
    let disposed = false;
    let width = 1;
    let height = 1;
    let dpr = 1;

    const resize = () => {
      dpr = Math.min(window.devicePixelRatio || 1, 2);
      width = canvas.clientWidth;
      height = canvas.clientHeight;
      const w = Math.max(1, Math.floor(width * dpr));
      const h = Math.max(1, Math.floor(height * dpr));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
    };

    const update = (dtRaw: number) => {
      if (
        pausedRef.current ||
        !enabledRef.current ||
        width < 320 ||
        height < 240
      ) {
        return;
      }
      const dt = Math.min(Math.max(dtRaw, 0), 0.05);
      engine.elapsed += dt;

      const t = engine.elapsed;
      const baseWave = 0.5 + 0.5 * Math.sin(t * (TAU / 116) - 1.1);
      const modWave = 0.5 + 0.5 * Math.sin(t * (TAU / 49) + 0.7);
      const stormRaw = 0.65 * baseWave + 0.35 * modWave;
      const storm = Math.pow(Math.min(1, Math.max(0, (stormRaw - 0.18) / 0.76)), 1.35);
      engine.stormIntensity = storm;

      const calmBreeze = 12 * Math.sin(t * (TAU / 29));
      const gust = 0.5 + 0.5 * Math.sin(t * (TAU / 13) + 0.4);
      const blizzardWind = 115 + 135 * storm + 45 * storm * gust;
      const dir = Math.sin(t * (TAU / 240)) >= -0.35 ? 1 : -0.85;
      engine.windVx = calmBreeze * (1 - storm) + dir * blizzardWind * storm;

      const activeCount = Math.round(95 + (POOL_SIZE - 95) * storm);
      const refW = Math.max(width, 960);
      const refH = Math.max(height, 640);
      const maxDrift = Math.min(height * 0.21, MAX_DRIFT_PX);
      const baseDeposit = (MAX_DRIFT_PX / TARGET_ACCUM_SECONDS) * 2.2;

      for (let i = 0; i < Math.min(activeCount, engine.flakes.length); i += 1) {
        const f = engine.flakes[i];
        const layerWind = f.layer === "far" ? 0.35 : f.layer === "mid" ? 0.72 : 1.15;
        const speedMul = 1 + storm * 0.85;
        const sway = Math.sin(t * f.swayFreq + f.phase) * f.swayAmp;
        const turb = Math.cos(t * 3.1 + f.phase * 2.3) * 24 * storm;
        const vx = engine.windVx * layerWind + sway + turb;
        const vy = f.fallSpeed * speedMul;

        f.nx = (((f.nx + (vx / refW) * dt) % 1) + 1) % 1;
        f.ny += (vy / refH) * dt;
        f.spin = (f.spin + f.spinSpeed * (1 + storm * 0.6) * dt) % TAU;

        const bin = Math.min(DRIFT_BINS - 1, Math.round(f.nx * (DRIFT_BINS - 1)));
        const dh = Math.min(engine.drifts[bin], maxDrift);
        const surfaceNy = 1 - dh / height;
        if (f.ny >= surfaceNy) {
          depositSnow(engine, f.nx, f.driftWeight, baseDeposit, maxDrift);
          engine.flakes[i] = spawnFlake(rand, f.layer, refH);
        }
      }

      relaxDrifts(engine, dt, maxDrift);
    };

    const draw = (now: number) => {
      if (disposed) return;
      raf = 0;
      resize();
      const dt = last === 0 ? 1 / 60 : Math.min(Math.max((now - last) / 1000, 0), 0.05);
      last = now;
      update(dt);

      if (!enabledRef.current) {
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        engine.lastDrawState = "";
      } else {
        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
        ctx.clearRect(0, 0, width, height);
        paint(ctx, engine, width, height, darkRef.current);
      }

      const state = `${pausedRef.current}:${enabledRef.current}:${width}x${height}:${darkRef.current}`;
      if (!pausedRef.current && enabledRef.current) {
        raf = requestAnimationFrame(draw);
      } else if (state !== engine.lastDrawState) {
        engine.lastDrawState = state;
        raf = requestAnimationFrame(draw);
      }
    };

    const observer = new ResizeObserver(() => {
      resize();
      engine.lastDrawState = "";
      last = 0;
      if (!raf) raf = requestAnimationFrame(draw);
    });
    observer.observe(canvas);

    wakeRef.current = () => {
      if (disposed) return;
      engine.lastDrawState = "";
      last = 0;
      if (!raf) raf = requestAnimationFrame(draw);
    };

    raf = requestAnimationFrame(draw);

    return () => {
      disposed = true;
      cancelAnimationFrame(raf);
      observer.disconnect();
      wakeRef.current = () => {};
    };
  }, []);

  return <canvas ref={canvasRef} className="snow-canvas" aria-hidden="true" />;
}

interface SnowEngine {
  flakes: Flake[];
  drifts: Float32Array;
  elapsed: number;
  stormIntensity: number;
  windVx: number;
  lastDrawState: string;
}

function depositSnow(
  engine: SnowEngine,
  nx: number,
  weight: number,
  baseDeposit: number,
  maxDrift: number,
) {
  const len = engine.drifts.length;
  const x = Math.min(1, Math.max(0, nx));
  const center = Math.round(x * (len - 1));
  const duneShape =
    0.62 +
    0.46 * Math.abs(Math.cos(x * TAU * 1.45 - 0.6)) +
    0.34 * Math.pow(Math.abs(x - 0.5) * 2, 1.4);
  const amount =
    baseDeposit * (0.72 + 0.58 * engine.stormIntensity) * weight * duneShape * 7.5;
  const kernel: Array<[number, number]> = [
    [-4, 0.03],
    [-3, 0.06],
    [-2, 0.11],
    [-1, 0.18],
    [0, 0.24],
    [1, 0.18],
    [2, 0.11],
    [3, 0.06],
    [4, 0.03],
  ];
  for (const [offset, kw] of kernel) {
    const idx = Math.min(len - 1, Math.max(0, center + offset));
    engine.drifts[idx] = Math.min(engine.drifts[idx] + amount * kw, maxDrift);
  }
}

function relaxDrifts(engine: SnowEngine, dt: number, maxDrift: number) {
  const n = engine.drifts.length;
  const maxSlope = 1.45;
  const blend = Math.min(dt * 4.5, 0.45);
  for (let i = 0; i < n - 1; i += 1) {
    const diff = engine.drifts[i] - engine.drifts[i + 1];
    if (Math.abs(diff) > maxSlope) {
      const excess = (Math.abs(diff) - maxSlope) * 0.48 * Math.max(blend, 0.22);
      if (diff > 0) {
        engine.drifts[i] -= excess;
        engine.drifts[i + 1] = Math.min(engine.drifts[i + 1] + excess, maxDrift);
      } else {
        engine.drifts[i] = Math.min(engine.drifts[i] + excess, maxDrift);
        engine.drifts[i + 1] -= excess;
      }
    }
  }
}

function sampleDrift(drifts: Float32Array, u: number): number {
  const n = drifts.length;
  const pos = Math.min(1, Math.max(0, u)) * (n - 1);
  const i0 = Math.min(n - 1, Math.floor(pos));
  const i1 = Math.min(n - 1, i0 + 1);
  const frac = pos - i0;
  return drifts[i0] * (1 - frac) + drifts[i1] * frac;
}

function paint(
  ctx: CanvasRenderingContext2D,
  engine: SnowEngine,
  width: number,
  height: number,
  dark: boolean,
) {
  const active = Math.round(95 + (POOL_SIZE - 95) * engine.stormIntensity);
  const storm = engine.stormIntensity;
  const baseRgb = dark ? [234, 244, 255] : [255, 255, 255];

  ctx.save();
  ctx.globalCompositeOperation = "lighter";

  for (let i = 0; i < active; i += 1) {
    const f = engine.flakes[i];
    if (f.layer === "near" || f.ny < -0.05) continue;
    const x = f.nx * width;
    const y = f.ny * height;
    const a = dark ? f.alpha / 255 : (f.alpha * 0.85) / 255;
    const col = `rgba(${baseRgb[0]}, ${baseRgb[1]}, ${baseRgb[2]}, ${a.toFixed(3)})`;

    if (storm > 0.45 && f.layer === "mid") {
      const tailX = x - engine.windVx * 0.018;
      const tailY = y - f.fallSpeed * 0.018;
      ctx.strokeStyle = col;
      ctx.lineWidth = f.radius * 0.9;
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(tailX, tailY);
      ctx.lineTo(x, y);
      ctx.stroke();
    } else if (f.layer === "mid") {
      const halo = `rgba(${baseRgb[0]}, ${baseRgb[1]}, ${baseRgb[2]}, ${(a / 3).toFixed(3)})`;
      ctx.fillStyle = halo;
      ctx.beginPath();
      ctx.arc(x, y, f.radius * 1.45, 0, TAU);
      ctx.fill();
      ctx.fillStyle = col;
      ctx.beginPath();
      ctx.arc(x, y, f.radius * 0.78, 0, TAU);
      ctx.fill();
    } else {
      ctx.fillStyle = col;
      ctx.beginPath();
      ctx.arc(x, y, f.radius, 0, TAU);
      ctx.fill();
    }
  }

  for (let i = 0; i < active; i += 1) {
    const f = engine.flakes[i];
    if (f.layer !== "near" || f.ny < -0.05) continue;
    const x = f.nx * width;
    const y = f.ny * height;
    const halo = dark
      ? `rgba(212, 234, 255, ${(f.alpha / 5 / 255).toFixed(3)})`
      : `rgba(245, 252, 255, ${(f.alpha / 4 / 255).toFixed(3)})`;
    const core = `rgba(246, 251, 255, ${((f.alpha * 0.8) / 255).toFixed(3)})`;

    if (f.crystal && storm < 0.68) {
      drawCrystal(ctx, x, y, f.radius, f.spin, halo, core);
    } else {
      ctx.fillStyle = halo;
      ctx.beginPath();
      ctx.arc(x, y, f.radius * 1.55, 0, TAU);
      ctx.fill();
      ctx.fillStyle = core;
      ctx.beginPath();
      ctx.arc(x, y, f.radius * 0.72, 0, TAU);
      ctx.fill();
    }
    if (storm > 0.4) {
      ctx.strokeStyle = halo;
      ctx.lineWidth = f.radius * 0.82;
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(x - engine.windVx * 0.024, y - f.fallSpeed * 0.024);
      ctx.lineTo(x, y);
      ctx.stroke();
    }
  }
  ctx.restore();

  paintDrifts(ctx, engine, width, height, dark);
}

function drawCrystal(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  radius: number,
  spin: number,
  halo: string,
  core: string,
) {
  ctx.fillStyle = halo;
  ctx.beginPath();
  ctx.arc(x, y, radius * 1.45, 0, TAU);
  ctx.fill();

  ctx.strokeStyle = core;
  ctx.lineWidth = Math.max(1, radius * 0.24);
  ctx.lineCap = "round";
  for (let arm = 0; arm < 3; arm += 1) {
    const angle = spin + arm * (Math.PI / 3);
    const dx = Math.cos(angle);
    const dy = Math.sin(angle);
    const px = -dy;
    const py = dx;
    ctx.beginPath();
    ctx.moveTo(x - dx * radius, y - dy * radius);
    ctx.lineTo(x + dx * radius, y + dy * radius);
    ctx.stroke();

    if (radius >= 4) {
      ctx.lineWidth = Math.max(0.8, radius * 0.16);
      for (const sign of [-1, 1]) {
        const tipX = x + dx * radius * 0.58 * sign;
        const tipY = y + dy * radius * 0.58 * sign;
        const sx = (dx * 0.28 * sign + px * 0.26) * radius;
        const sy = (dy * 0.28 * sign + py * 0.26) * radius;
        ctx.beginPath();
        ctx.moveTo(tipX, tipY);
        ctx.lineTo(tipX + sx, tipY + sy);
        ctx.stroke();
        const sx2 = (dx * 0.28 * sign - px * 0.26) * radius;
        const sy2 = (dy * 0.28 * sign - py * 0.26) * radius;
        ctx.beginPath();
        ctx.moveTo(tipX, tipY);
        ctx.lineTo(tipX + sx2, tipY + sy2);
        ctx.stroke();
      }
      ctx.lineWidth = Math.max(1, radius * 0.24);
    }
  }
  ctx.fillStyle = core;
  ctx.beginPath();
  ctx.arc(x, y, Math.max(1, radius * 0.26), 0, TAU);
  ctx.fill();
}

function paintDrifts(
  ctx: CanvasRenderingContext2D,
  engine: SnowEngine,
  width: number,
  height: number,
  dark: boolean,
) {
  let maxH = 0;
  for (let i = 0; i < engine.drifts.length; i += 1) {
    if (engine.drifts[i] > maxH) maxH = engine.drifts[i];
  }
  if (maxH < 0.35) return;

  const maxRender = Math.min(height * 0.21, MAX_DRIFT_PX);
  const ridge: number[] = [];
  for (let s = 0; s <= RENDER_SAMPLES; s += 1) {
    const u = s / RENDER_SAMPLES;
    const du = 1 / RENDER_SAMPLES;
    const dh =
      (0.25 * sampleDrift(engine.drifts, u - du) +
        0.5 * sampleDrift(engine.drifts, u) +
        0.25 * sampleDrift(engine.drifts, u + du)) *
      1;
    ridge.push(Math.min(dh, maxRender));
  }

  const layers = [
    {
      scale: 1.22,
      off: 2.2,
      top: dark ? "rgba(154,194,236,.37)" : "rgba(198,222,248,.49)",
      bottom: dark ? "rgba(110,148,196,.53)" : "rgba(172,204,238,.61)",
      phase: 0.045,
    },
    {
      scale: 0.82,
      off: 1.1,
      top: dark ? "rgba(206,228,250,.57)" : "rgba(228,240,254,.65)",
      bottom: dark ? "rgba(155,188,226,.69)" : "rgba(202,222,246,.75)",
      phase: -0.02,
    },
  ];

  for (const layer of layers) {
    const grad = ctx.createLinearGradient(0, height - maxRender, 0, height);
    grad.addColorStop(0, layer.top);
    grad.addColorStop(1, layer.bottom);
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.moveTo(0, height);
    for (let s = 0; s <= RENDER_SAMPLES; s += 1) {
      const u = s / RENDER_SAMPLES;
      const sample = sampleDrift(engine.drifts, Math.min(1, Math.max(0, u + layer.phase)));
      const dh = Math.min(sample * layer.scale + layer.off, height * 0.24);
      const x = u * width;
      const y = height - dh;
      if (s === 0) ctx.lineTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.lineTo(width, height);
    ctx.closePath();
    ctx.fill();
  }

  const crestGrad = ctx.createLinearGradient(0, height - maxRender, 0, height);
  crestGrad.addColorStop(0, dark ? "rgba(244,249,255,.88)" : "rgba(255,255,255,.93)");
  crestGrad.addColorStop(1, dark ? "rgba(204,222,242,.82)" : "rgba(236,245,255,.86)");
  ctx.fillStyle = crestGrad;
  ctx.beginPath();
  ctx.moveTo(0, height);
  for (let s = 0; s <= RENDER_SAMPLES; s += 1) {
    const u = s / RENDER_SAMPLES;
    ctx.lineTo(u * width, height - ridge[s] - 0.4);
  }
  ctx.lineTo(width, height);
  ctx.closePath();
  ctx.fill();

  // Frosty sparkle dust sitting on the crest line.
  ctx.save();
  ctx.globalCompositeOperation = "lighter";
  for (let s = 4; s < RENDER_SAMPLES; s += 7) {
    const u = s / RENDER_SAMPLES;
    const dh = ridge[s];
    if (dh < 2.5) continue;
    const drift = sampleDrift(engine.drifts, u);
    if (drift < 1.2) continue;
    const twinkle = 0.25 + 0.75 * Math.abs(Math.sin(engine.elapsed * 0.7 + s * 1.7));
    const alpha = (dark ? 0.55 : 0.7) * twinkle;
    ctx.fillStyle = `rgba(255,255,255,${alpha.toFixed(3)})`;
    ctx.beginPath();
    ctx.arc(u * width + Math.sin(s * 3.1) * 4, height - dh + 2 + Math.cos(s * 1.3) * 1.5, 0.9 + (s % 3) * 0.35, 0, TAU);
    ctx.fill();
  }
  ctx.restore();
}
