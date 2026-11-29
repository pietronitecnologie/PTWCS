// Aggancio tra componenti lineari (nastri, rulliere, trasporti a lunghezza variabile, tubi):
// le estremità si attaccano alle estremità o ai fianchi degli altri, e la lunghezza in
// metri (fisica) si traduce in pixel con la scala della vista.
import { axis, arcGeo } from './physics.js';

/** Componenti con un asse di trasporto: nastri, linee/tubi, simboli a lunghezza variabile, componenti fisici nastro/tubo. */
export function isLinear(c, symbols = {}) {
  if (c.type === 'conveyor' || c.type === 'line') return true;
  if (['conveyor', 'pipe'].includes(c.physics?.kind)) return true;
  return c.type === 'symbol' && symbols[c.props?.symbol]?.fit === 'length';
}

const r2 = (v) => Math.round(v * 2) / 2;

/** Posiziona il componente con l'inizio dell'asse in (x0, y0) e lunghezza w, mantenendo la rotazione. */
export function placeAxis(c, x0, y0, w) {
  const a = axis(c);
  const cx = x0 + a.ux * w / 2, cy = y0 + a.uy * w / 2;
  c.w = r2(w);
  c.x = r2(cx - c.w / 2);
  c.y = r2(cy - c.h / 2);
}

/** Estremità dell'asse (inizio e fine). */
export function ports(c) {
  const g = arcGeo(c);
  if (g) {
    const [x0, y0] = g.pt(0), [x1, y1] = g.pt(1);
    return [{ x: x0, y: y0, end: 0 }, { x: x1, y: y1, end: 1 }];
  }
  const a = axis(c);
  return [{ x: a.x0, y: a.y0, end: 0 }, { x: a.x1, y: a.y1, end: 1 }];
}

/**
 * Punto di aggancio più vicino a `p` tra i componenti `targets`: prima le estremità,
 * poi i fianchi (immissioni e trasferimenti laterali). Ritorna {x, y, kind, c, d} o null.
 */
export function nearest(p, targets, tol) {
  let best = null;
  const take = (x, y, kind, c, penalty) => {
    const d = Math.hypot(x - p.x, y - p.y);
    if (d <= tol && (!best || d + penalty < best.d + best.penalty)) best = { x, y, kind, c, d, penalty };
  };
  for (const c of targets) {
    const a = axis(c);
    for (const q of ports(c)) take(q.x, q.y, 'end', c, 0);
    if (arcGeo(c)) continue;
    // fianchi: le due linee del bordo lungo (asse ± h/2)
    const nx = -a.uy, ny = a.ux;
    for (const side of [-1, 1]) {
      const ex = a.x0 + nx * side * a.h / 2, ey = a.y0 + ny * side * a.h / 2;
      const s = (p.x - ex) * a.ux + (p.y - ey) * a.uy;
      if (s < 0 || s > a.w) continue;
      take(ex + a.ux * s, ey + a.uy * s, 'side', c, tol / 3);
    }
  }
  return best;
}

/**
 * Spostamento di un gruppo: il vettore (dx, dy) che porta un'estremità di un componente
 * spostato sul punto di aggancio più vicino di un componente fermo.
 */
export function snapMove(moving, others, tol) {
  let best = null;
  for (const c of moving) {
    for (const q of ports(c)) {
      const t = nearest(q, others, tol);
      if (t && (!best || t.d + t.penalty < best.t.d + best.t.penalty)) best = { t, dx: t.x - q.x, dy: t.y - q.y };
    }
  }
  return best;
}

/** Lunghezza del disegno in metri, con la scala della vista (mm/px). */
export const drawnLength = (c, scaleMm) => (c.w * scaleMm) / 1000;

/** Larghezza in px per una lunghezza in metri. */
export const pxForLength = (m, scaleMm) => (m * 1000) / scaleMm;
