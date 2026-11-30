// Formatação de tamanhos, números e datas em português.
// No Mac os tamanhos seguem o Finder (1 GB = 1000³ bytes); no Windows seguem o Explorer (1 GB = 1024³).

export const isMac = navigator.userAgent.includes("Mac");
export const isWindows = navigator.userAgent.includes("Windows");
export const fileManager = isMac ? "Finder" : "Explorer";

const BASE = isMac ? 1000 : 1024;
const UNITS = ["KB", "MB", "GB", "TB", "PB"];

const nf1 = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 1, minimumFractionDigits: 1 });
const nf0 = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 0 });
const df = new Intl.DateTimeFormat("pt-BR", { day: "2-digit", month: "2-digit", year: "numeric" });
const dtf = new Intl.DateTimeFormat("pt-BR", { dateStyle: "long", timeStyle: "short" });

export function bytes(n: number): string {
  if (n < BASE) return n === 1 ? "1 byte" : `${nf0.format(n)} bytes`;
  let v = n / BASE;
  let i = 0;
  while (v >= BASE && i < UNITS.length - 1) {
    v /= BASE;
    i++;
  }
  return `${v >= 100 ? nf0.format(v) : nf1.format(v)} ${UNITS[i]}`;
}

export function count(n: number): string {
  return nf0.format(n);
}

export function plural(n: number, one: string, many: string): string {
  return `${count(n)} ${n === 1 ? one : many}`;
}

export function pct(f: number): string {
  if (f <= 0) return "0%";
  if (f < 0.001) return "<0,1%";
  return `${nf1.format(f * 100)}%`;
}

export function date(secs: number): string {
  return secs > 0 ? df.format(new Date(secs * 1000)) : "—";
}

export function dateLong(secs: number): string {
  return secs > 0 ? dtf.format(new Date(secs * 1000)) : "—";
}

export function duration(ms: number): string {
  if (ms < 1000) return `${nf0.format(ms)} ms`;
  const s = ms / 1000;
  if (s < 60) return `${nf1.format(s)} s`;
  const m = Math.floor(s / 60);
  return `${m} min ${nf0.format(s - m * 60)} s`;
}

/** Corta o meio de um caminho longo, mantendo o começo e o fim. */
export function middle(s: string, max = 90): string {
  if (s.length <= max) return s;
  const half = Math.floor((max - 1) / 2);
  return `${s.slice(0, half)}…${s.slice(s.length - half)}`;
}

export function baseName(p: string): string {
  const parts = p.split(/[\\/]/).filter(Boolean);
  return parts.length ? parts[parts.length - 1] : p;
}
