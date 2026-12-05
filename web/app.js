/* Vigie — interface web (graphiques, dessins, liste de suivi, alarmes) */
(() => {
'use strict';
const LWC = window.LightweightCharts;
const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

// ============================================================ utilitaires
const TFS = [['1m', '1m'], ['5m', '5m'], ['15m', '15m'], ['30m', '30m'], ['1h', '1H'], ['2h', '2H'], ['4h', '4H'], ['1d', '1J'], ['1w', '1S'], ['1M', '1M'], ['3M', '3M']];
const TF_SEC = { '1m': 60, '5m': 300, '15m': 900, '30m': 1800, '1h': 3600, '2h': 7200, '4h': 14400, '1d': 86400, '1w': 604800, '1M': 2629800, '3M': 7889400 };
const TZ = -new Date().getTimezoneOffset() * 60;      // décalage pour afficher l'heure locale
const CUR = { EUR: '€', USD: '$', GBP: '£', JPY: '¥', CHF: 'CHF' };
const isTouch = matchMedia('(pointer: coarse)').matches;
const mobile = () => matchMedia('(max-width: 860px)').matches;

function decimalsFor(p) { p = Math.abs(p); return p >= 1000 ? 2 : p >= 1 ? 2 : p >= 0.01 ? 4 : 6; }
function fmt(p, d) {
  if (p == null || !isFinite(p)) return '—';
  d = d ?? decimalsFor(p);
  return p.toLocaleString('fr-FR', { minimumFractionDigits: d, maximumFractionDigits: d });
}
function fmtShort(p) { return fmt(p, Math.abs(p) >= 10000 ? 0 : decimalsFor(p)); }
function fmtPct(c) { return (c >= 0 ? '+' : '') + c.toFixed(2).replace('.', ',') + ' %'; }
function shortSym(s) { return s.replace(/^BINANCE:/, ''); }
function curSym(c) { return CUR[c] ?? c ?? ''; }
function parsePrice(t) { return parseFloat(String(t).replace(/[\s €$]/g, '').replace(',', '.')); }
function esc(s) { return String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c])); }
function debounce(fn, ms) { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); }; }
function uid() { return Date.now().toString(36) + Math.random().toString(36).slice(2, 6); }
function toast(msg, cls = '') {
  const t = $('#toast'); t.className = 'show ' + cls; t.innerHTML = msg;
  clearTimeout(toast._t); toast._t = setTimeout(() => (t.className = ''), cls === 'alarm' ? 7000 : 2600);
}
const store = {
  get(k, d) { try { const v = localStorage.getItem('vigie_' + k); return v == null ? d : JSON.parse(v); } catch { return d; } },
  set(k, v) { try { localStorage.setItem('vigie_' + k, JSON.stringify(v)); } catch {} },
};

// ============================================================ API
let CODE = store.get('code', '');
async function api(path, opts = {}) {
  const r = await fetch('api' + path, {
    ...opts,
    headers: { 'Content-Type': 'application/json', 'X-Vigie-Code': CODE, ...(opts.headers || {}) },
    body: opts.body && typeof opts.body !== 'string' ? JSON.stringify(opts.body) : opts.body,
  });
  if (r.status === 401) { showLogin(); throw new Error('non autorisé'); }
  const data = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(data.error || 'Erreur ' + r.status);
  return data;
}

// ============================================================ état
const S = {
  symbol: store.get('symbol', 'BINANCE:BTCEUR'),
  tf: store.get('tf', '1h'),
  name: '', currency: '',
  bars: [],               // temps "graphique" (heure locale)
  watch: [], groups: [], quotes: {}, alarms: [], alarmRev: -1, seenTriggered: null,
  drawings: [], selected: null, tool: 'cursor', pending: null, hover: null, drag: null,
  color: store.get('color', '#4c9cff'),
};

// ============================================================ connexion
function showLogin() { $('#app').hidden = true; $('#login').hidden = false; $('#loginCode').focus(); }
$('#loginForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  CODE = $('#loginCode').value.trim();
  try {
    await api('/auth/check');
    store.set('code', CODE);
    $('#login').hidden = true;
    start();
  } catch { $('#loginErr').textContent = 'Code incorrect.'; }
});

// ============================================================ graphique
let chart, candleSeries, volSeries, alarmLines = [];
function initChart() {
  chart = LWC.createChart($('#chart'), {
    autoSize: true,
    layout: { background: { type: 'solid', color: '#0e1015' }, textColor: '#8b91a1', fontFamily: 'Inter, Segoe UI, system-ui, sans-serif', fontSize: 11, attributionLogo: true },
    grid: { vertLines: { color: '#181c25' }, horzLines: { color: '#181c25' } },
    crosshair: { mode: LWC.CrosshairMode.Normal, vertLine: { color: '#5d6475', labelBackgroundColor: '#2a3040' }, horzLine: { color: '#5d6475', labelBackgroundColor: '#2a3040' } },
    rightPriceScale: { borderColor: '#242936' },
    timeScale: { borderColor: '#242936', timeVisible: true, secondsVisible: false, rightOffset: 10 },
    localization: { locale: 'fr-FR', priceFormatter: (p) => fmt(p, S.prec) },
  });
  candleSeries = chart.addSeries(LWC.CandlestickSeries, {
    upColor: '#22c38e', downColor: '#f0505f', borderVisible: false, wickUpColor: '#22c38e', wickDownColor: '#f0505f',
  });
  candleSeries.priceScale().applyOptions({ scaleMargins: { top: 0.08, bottom: 0.2 } });
  volSeries = chart.addSeries(LWC.HistogramSeries, { priceScaleId: 'vol', priceFormat: { type: 'volume' }, lastValueVisible: false, priceLineVisible: false });
  chart.priceScale('vol').applyOptions({ scaleMargins: { top: 0.84, bottom: 0 } });

  chart.timeScale().subscribeVisibleLogicalRangeChange(scheduleDraw);
  chart.subscribeCrosshairMove((p) => { S.hover = p.point && p.logical != null ? p.point : null; updateLegend(p); scheduleDraw(); });
  chart.subscribeClick(onChartClick);

  const wrap = $('#chartWrap');
  new ResizeObserver(() => { sizeOverlay(); scheduleDraw(); }).observe(wrap);
  ['wheel', 'pointermove', 'pointerup', 'touchmove'].forEach((ev) => wrap.addEventListener(ev, scheduleDraw, { passive: true }));
  wrap.addEventListener('pointerdown', onPointerDown, true);   // phase de capture : avant le graphique
  sizeOverlay();
}

async function loadSymbol(symbol, tf = S.tf) {
  S.symbol = symbol; S.tf = tf; S.selected = null; setTool('cursor');
  store.set('symbol', symbol); store.set('tf', tf);
  renderTfs(); updateDelBtn();
  $$('#watchList .w-item, #favbar .fav').forEach((el) => el.classList.toggle('active', el.dataset.sym === symbol));
  $('#loading').hidden = false;
  try {
    const [c, dr] = await Promise.all([
      api(`/candles?symbol=${encodeURIComponent(symbol)}&tf=${tf}`),
      api(`/drawings?symbol=${encodeURIComponent(symbol)}`),
    ]);
    if (S.symbol !== symbol || S.tf !== tf) return;      // l'utilisateur a changé entre-temps
    S.name = c.name; S.currency = c.currency;
    S.bars = c.candles.map((k) => ({ ...k, time: k.time + TZ }));
    const last = S.bars[S.bars.length - 1];
    S.prec = decimalsFor(last ? last.close : 1);
    candleSeries.applyOptions({ priceFormat: { type: 'price', precision: S.prec, minMove: 1 / 10 ** S.prec } });
    candleSeries.setData(S.bars);
    volSeries.setData(S.bars.map((b) => ({ time: b.time, value: b.volume, color: b.close >= b.open ? 'rgba(34,195,142,.35)' : 'rgba(240,80,95,.35)' })));
    const nVis = { '1M': 120, '3M': 80, '1w': 200 }[tf] || (mobile() ? 90 : 160);
    chart.timeScale().setVisibleLogicalRange({ from: Math.max(-4, S.bars.length - nVis), to: S.bars.length + 8 });
    S.drawings = Array.isArray(dr) ? dr : [];
    $('#symName').textContent = shortSym(symbol);
    $('#symLogo').innerHTML = logoHtml(symbol, 'sm');
    document.title = `${shortSym(symbol)} · Vigie`;
    updateHeaderQuote(); updateLegend({}); renderAlarmLines(); scheduleDraw();
  } catch (e) {
    toast('⚠ ' + esc(e.message));
  } finally { $('#loading').hidden = true; }
}

async function refreshCandles() {
  if (!S.bars.length || document.hidden) return;
  const sym = S.symbol, tf = S.tf;
  try {
    const c = await api(`/candles?symbol=${encodeURIComponent(sym)}&tf=${tf}`);
    if (sym !== S.symbol || tf !== S.tf) return;
    const lastT = S.bars[S.bars.length - 1].time;
    for (const k of c.candles) {
      const b = { ...k, time: k.time + TZ };
      if (b.time < lastT) continue;
      candleSeries.update(b);
      volSeries.update({ time: b.time, value: b.volume, color: b.close >= b.open ? 'rgba(34,195,142,.35)' : 'rgba(240,80,95,.35)' });
      if (b.time === S.bars[S.bars.length - 1].time) S.bars[S.bars.length - 1] = b; else S.bars.push(b);
    }
    updateLegend({});
  } catch {}
}

function updateLegend(p) {
  const bar = (p && p.seriesData && p.seriesData.get(candleSeries)) || S.bars[S.bars.length - 1];
  const name = esc(S.name || shortSym(S.symbol));
  const tfl = TFS.find((t) => t[0] === S.tf)?.[1] ?? S.tf;
  if (!bar) { $('#legend').innerHTML = `<div class="t">${name} · ${tfl}</div>`; return; }
  const c = bar.close >= bar.open ? 'up' : 'down';
  $('#legend').innerHTML = `<div class="t">${name} · ${tfl} · <span class="dim">${esc(curSym(S.currency))}</span></div>
    <div>O <b class="${c}">${fmt(bar.open, S.prec)}</b> H <b class="${c}">${fmt(bar.high, S.prec)}</b> B <b class="${c}">${fmt(bar.low, S.prec)}</b> C <b class="${c}">${fmt(bar.close, S.prec)}</b></div>`;
}

function renderTfs() {
  $('#tfs').innerHTML = TFS.map(([v, l]) => `<button data-tf="${v}" class="${v === S.tf ? 'active' : ''}">${l}</button>`).join('');
}
$('#tfs').addEventListener('click', (e) => { const b = e.target.closest('button'); if (b && b.dataset.tf !== S.tf) loadSymbol(S.symbol, b.dataset.tf); });

// ============================================================ conversions temps / logique
function timeToLogical(t) {
  const b = S.bars, n = b.length, step = TF_SEC[S.tf];
  if (!n) return null;
  if (t <= b[0].time) return (t - b[0].time) / step;
  if (t >= b[n - 1].time) return n - 1 + (t - b[n - 1].time) / step;
  let lo = 0, hi = n - 1;
  while (hi - lo > 1) { const m = (lo + hi) >> 1; if (b[m].time <= t) lo = m; else hi = m; }
  return lo + (t - b[lo].time) / (b[hi].time - b[lo].time);
}
function logicalToTime(l) {
  const b = S.bars, n = b.length, step = TF_SEC[S.tf];
  if (l <= 0) return b[0].time + l * step;
  if (l >= n - 1) return b[n - 1].time + (l - (n - 1)) * step;
  const i = Math.floor(l), f = l - i;
  return b[i].time + f * (b[i + 1].time - b[i].time);
}
// La bibliothèque ne convertit que des positions entières : on interpole nous-mêmes.
function lRef() {
  const ts = chart.timeScale(), r = ts.getVisibleLogicalRange();
  const l0 = Math.round(r ? r.from : 0);
  const x0 = ts.logicalToCoordinate(l0), x1 = ts.logicalToCoordinate(l0 + 1);
  if (x0 == null || x1 == null) return null;
  return { l0, x0, sp: (x1 - x0) || ts.options().barSpacing || 6 };
}
function lToX(l) { const r = lRef(); return r ? r.x0 + (l - r.l0) * r.sp : null; }
function xToL(x) { const r = lRef(); return r ? r.l0 + (x - r.x0) / r.sp : null; }
// point de dessin {t: secondes UTC, p: prix} <-> pixels
function toXY(pt) {
  const l = timeToLogical(pt.t + TZ);
  if (l == null) return null;
  const x = lToX(l);
  const y = candleSeries.priceToCoordinate(pt.p);
  if (x == null || y == null) return null;
  return { x, y };
}
function fromXY(x, y) {
  const l = xToL(x);
  const p = candleSeries.coordinateToPrice(y);
  if (l == null || p == null || !S.bars.length) return null;
  return { t: Math.round(logicalToTime(l) - TZ), p };
}

// ============================================================ dessins : rendu
const overlay = $('#overlay'); const ctx = overlay.getContext('2d');
let drawQueued = false;
function sizeOverlay() {
  const r = $('#chartWrap').getBoundingClientRect(), dpr = devicePixelRatio || 1;
  overlay.width = Math.round(r.width * dpr); overlay.height = Math.round(r.height * dpr);
  overlay.style.width = r.width + 'px'; overlay.style.height = r.height + 'px';
}
function scheduleDraw() { if (!drawQueued) { drawQueued = true; requestAnimationFrame(draw); } }
function paneSize() {
  const w = overlay.width / (devicePixelRatio || 1), h = overlay.height / (devicePixelRatio || 1);
  return { w: w - candleSeries.priceScale().width(), h: h - chart.timeScale().height() };
}
const FIB = [0, 0.236, 0.382, 0.5, 0.618, 0.786, 1];

function draw() {
  drawQueued = false;
  if (!chart) return;
  const dpr = devicePixelRatio || 1;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, overlay.width, overlay.height);
  const { w, h } = paneSize();
  ctx.save();
  ctx.beginPath(); ctx.rect(0, 0, w, h); ctx.clip();
  for (const d of S.drawings) drawShape(d, d.id === S.selected, w);
  // aperçu du dessin en cours
  if (S.pending && S.hover) {
    const p2 = fromXY(S.hover.x, S.hover.y);
    if (p2) drawShape({ ...S.pending, points: [S.pending.points[0], p2] }, true, w, true);
  }
  ctx.restore();
  // étiquettes de prix des lignes horizontales (sur l'échelle de droite)
  for (const d of S.drawings) {
    if (d.type !== 'hline') continue;
    const y = candleSeries.priceToCoordinate(d.points[0].p);
    if (y == null || y < 0 || y > h) continue;
    priceTag(w, y, fmt(d.points[0].p, S.prec), d.color);
  }
}

function priceTag(x, y, text, color) {
  ctx.font = '11px Inter, Segoe UI, sans-serif';
  const tw = ctx.measureText(text).width + 10;
  ctx.fillStyle = color; ctx.beginPath(); ctx.roundRect(x + 1, y - 9, tw, 18, 3); ctx.fill();
  ctx.fillStyle = '#fff'; ctx.textBaseline = 'middle'; ctx.fillText(text, x + 6, y + 0.5);
}

function drawShape(d, sel, w, preview = false) {
  const pts = d.points.map(toXY);
  if (pts.some((p) => !p)) return;
  ctx.strokeStyle = d.color; ctx.fillStyle = d.color; ctx.lineWidth = sel ? 2 : 1.5;
  ctx.setLineDash(preview ? [5, 4] : []);
  const [a, b] = pts;
  if (d.type === 'trend' || d.type === 'ray') {
    let ex = b.x, ey = b.y;
    if (d.type === 'ray' && b.x !== a.x) { const k = (b.y - a.y) / (b.x - a.x); ex = b.x > a.x ? w + 50 : -50; ey = a.y + k * (ex - a.x); }
    line(a.x, a.y, ex, ey);
  } else if (d.type === 'hline') {
    line(0, a.y, w, a.y);
  } else if (d.type === 'rect') {
    ctx.globalAlpha = 0.14; ctx.fillRect(Math.min(a.x, b.x), Math.min(a.y, b.y), Math.abs(b.x - a.x), Math.abs(b.y - a.y));
    ctx.globalAlpha = 1; ctx.strokeRect(Math.min(a.x, b.x), Math.min(a.y, b.y), Math.abs(b.x - a.x), Math.abs(b.y - a.y));
  } else if (d.type === 'fib') {
    const x1 = Math.min(a.x, b.x), x2 = Math.max(a.x, b.x, w);
    const p0 = d.points[0].p, p1 = d.points[1].p;
    ctx.font = '11px Inter, Segoe UI, sans-serif'; ctx.textBaseline = 'bottom';
    FIB.forEach((lv, i) => {
      const price = p1 + (p0 - p1) * lv;
      const y = candleSeries.priceToCoordinate(price);
      if (y == null) return;
      if (i < FIB.length - 1) {
        const yn = candleSeries.priceToCoordinate(p1 + (p0 - p1) * FIB[i + 1]);
        ctx.globalAlpha = 0.06 + (i % 2) * 0.05; ctx.fillRect(x1, Math.min(y, yn), x2 - x1, Math.abs(yn - y)); ctx.globalAlpha = 1;
      }
      line(x1, y, x2, y);
      ctx.fillText(`${lv} (${fmt(price, S.prec)})`, x1 + 4, y - 2);
    });
    ctx.setLineDash([3, 3]); ctx.globalAlpha = 0.5; line(a.x, a.y, b.x, b.y); ctx.globalAlpha = 1; ctx.setLineDash([]);
  }
  if (sel && !preview) for (const p of handles(d)) handle(p.x, p.y);
}
function line(x1, y1, x2, y2) { ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(x2, y2); ctx.stroke(); }
function handle(x, y) { ctx.setLineDash([]); ctx.fillStyle = '#0e1015'; ctx.beginPath(); ctx.arc(x, y, isTouch ? 7 : 5, 0, 7); ctx.fill(); ctx.lineWidth = 2; ctx.stroke(); }
function handles(d) {
  const pts = d.points.map(toXY).filter(Boolean);
  if (d.type === 'hline' && pts[0]) return [{ x: S.hover ? clamp(S.hover.x, 30, paneSize().w - 30) : paneSize().w / 2, y: pts[0].y, i: 0 }];
  return pts.map((p, i) => ({ ...p, i }));
}
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));

// ============================================================ dessins : interaction
function distSeg(px, py, ax, ay, bx, by) {
  const dx = bx - ax, dy = by - ay, L = dx * dx + dy * dy;
  const t = L ? clamp(((px - ax) * dx + (py - ay) * dy) / L, 0, 1) : 0;
  return Math.hypot(px - ax - t * dx, py - ay - t * dy);
}
function hitTest(x, y) {
  const tol = isTouch ? 16 : 7, w = paneSize().w;
  let best = null, bestD = tol;
  for (const d of S.drawings) {
    const pts = d.points.map(toXY); if (pts.some((p) => !p)) continue;
    const [a, b] = pts; let dist = Infinity;
    if (d.type === 'trend') dist = distSeg(x, y, a.x, a.y, b.x, b.y);
    else if (d.type === 'ray') { const k = b.x !== a.x ? (b.y - a.y) / (b.x - a.x) : 0; const ex = b.x > a.x ? w + 50 : -50; dist = distSeg(x, y, a.x, a.y, ex, a.y + k * (ex - a.x)); }
    else if (d.type === 'hline') dist = Math.abs(y - a.y);
    else if (d.type === 'rect') {
      const x1 = Math.min(a.x, b.x), x2 = Math.max(a.x, b.x), y1 = Math.min(a.y, b.y), y2 = Math.max(a.y, b.y);
      dist = x >= x1 && x <= x2 && y >= y1 && y <= y2 ? 0 : Math.min(distSeg(x, y, x1, y1, x2, y1), distSeg(x, y, x1, y2, x2, y2), distSeg(x, y, x1, y1, x1, y2), distSeg(x, y, x2, y1, x2, y2));
    } else if (d.type === 'fib') {
      const x1 = Math.min(a.x, b.x);
      if (x >= x1 - tol) for (const lv of FIB) { const yy = candleSeries.priceToCoordinate(d.points[1].p + (d.points[0].p - d.points[1].p) * lv); if (yy != null) dist = Math.min(dist, Math.abs(y - yy)); }
    }
    if (dist <= bestD) { best = d; bestD = dist; }
  }
  return best;
}

function onChartClick(param) {
  if (!param.point || S.drag?.moved) return;
  const { x, y } = param.point;
  if (S.tool === 'cursor') {
    const d = hitTest(x, y);
    S.selected = d ? d.id : null;
    updateDelBtn(); scheduleDraw();
    return;
  }
  const pt = fromXY(x, y); if (!pt) return;
  if (S.tool === 'alarm') { setTool('cursor'); openAlarmDialog(pt.p); return; }
  if (S.tool === 'hline') { addDrawing({ type: 'hline', points: [pt] }); return; }
  if (!S.pending) {
    S.pending = { id: uid(), type: S.tool, color: S.color, points: [pt] };
    S.hover = { x, y }; showHint('Cliquez le second point'); scheduleDraw();
  } else {
    const d = { ...S.pending, points: [S.pending.points[0], pt] };
    S.pending = null; addDrawing(d);
  }
}

function addDrawing(d) {
  d.id = d.id || uid(); d.color = d.color || S.color;
  S.drawings.push(d); S.selected = d.id;
  setTool('cursor'); saveDrawings(); updateDelBtn(); scheduleDraw();
}

// déplacement des poignées d'un dessin sélectionné
function onPointerDown(e) {
  if (S.tool !== 'cursor' || !S.selected) return;
  const d = S.drawings.find((x) => x.id === S.selected); if (!d) return;
  const r = $('#chartWrap').getBoundingClientRect(); const x = e.clientX - r.left, y = e.clientY - r.top;
  const tol = isTouch ? 20 : 9;
  const h = handles(d).find((p) => Math.hypot(p.x - x, p.y - y) <= tol);
  const onBody = !h && hitTest(x, y)?.id === d.id;
  if (!h && !onBody) return;
  e.stopPropagation(); e.preventDefault();
  const start = fromXY(x, y); const orig = d.points.map((p) => ({ ...p }));
  S.drag = { moved: false };
  const move = (ev) => {
    const p = fromXY(ev.clientX - r.left, ev.clientY - r.top); if (!p) return;
    S.drag.moved = true; S.hover = { x: ev.clientX - r.left, y: ev.clientY - r.top };
    if (h) d.points[h.i] = d.type === 'hline' ? { t: orig[0].t, p: p.p } : p;
    else d.points = orig.map((o) => ({ t: o.t + (p.t - start.t), p: o.p + (p.p - start.p) }));
    scheduleDraw();
  };
  const up = () => {
    window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up); window.removeEventListener('pointercancel', up);
    if (S.drag.moved) saveDrawings();
    setTimeout(() => (S.drag = null), 0);
  };
  window.addEventListener('pointermove', move); window.addEventListener('pointerup', up); window.addEventListener('pointercancel', up);
}

const saveDrawings = debounce(() => {
  api(`/drawings?symbol=${encodeURIComponent(S.symbol)}`, { method: 'PUT', body: S.drawings }).catch((e) => toast('⚠ ' + esc(e.message)));
}, 500);

function setTool(t) {
  S.tool = t; S.pending = null;
  $$('#tools [data-tool]').forEach((b) => b.classList.toggle('active', b.dataset.tool === t));
  const hints = { trend: 'Cliquez le premier point de la ligne', ray: 'Cliquez le point de départ', hline: 'Cliquez le niveau de prix', rect: 'Cliquez un premier coin', fib: 'Cliquez le point haut ou bas de départ', alarm: 'Cliquez le prix de l\'alarme sur le graphique' };
  showHint(hints[t]);
  chart.applyOptions({ crosshair: { mode: t === 'cursor' ? LWC.CrosshairMode.Normal : LWC.CrosshairMode.Normal } });
  scheduleDraw();
}
function showHint(t) { $('#hint').hidden = !t; $('#hint').textContent = t || ''; }
function updateDelBtn() { $('#delBtn').disabled = !S.selected; }
function deleteSelected() {
  if (!S.selected) return;
  S.drawings = S.drawings.filter((d) => d.id !== S.selected); S.selected = null;
  saveDrawings(); updateDelBtn(); scheduleDraw();
}
$('#tools').addEventListener('click', (e) => {
  const b = e.target.closest('[data-tool]'); if (!b) return;
  setTool(S.tool === b.dataset.tool && b.dataset.tool !== 'cursor' ? 'cursor' : b.dataset.tool);
});
$('#delBtn').addEventListener('click', deleteSelected);
$('#clearBtn').addEventListener('click', () => {
  if (!S.drawings.length) return;
  if (!confirm(`Effacer les ${S.drawings.length} dessin(s) de ${shortSym(S.symbol)} ?`)) return;
  S.drawings = []; S.selected = null; saveDrawings(); updateDelBtn(); scheduleDraw();
});
$('#colorPick').value = S.color;
$('#colorPick').addEventListener('input', (e) => {
  S.color = e.target.value; store.set('color', S.color);
  const d = S.drawings.find((x) => x.id === S.selected);
  if (d) { d.color = S.color; saveDrawings(); scheduleDraw(); }
});
document.addEventListener('keydown', (e) => {
  if (e.target.matches('input, textarea') || document.querySelector('dialog[open]')) return;
  if (e.key === 'Escape') { setTool('cursor'); S.selected = null; updateDelBtn(); scheduleDraw(); }
  if (e.key === 'Delete' || e.key === 'Backspace') deleteSelected();
  if (e.key === '/' || (e.ctrlKey && e.key === 'k')) { e.preventDefault(); openSearch(); }
});

// ============================================================ liste de suivi
const FLAGS = { red: '#f0505f', orange: '#ff9f43', yellow: '#f0d43a', green: '#22c38e', cyan: '#2ec4d6', blue: '#4c9cff', purple: '#b07cff' };
const QUOTES_RE = /(USDT|USDC|FDUSD|EUR|BTC|ETH|BNB)$/;
let collapsed = new Set(store.get('collapsed', []));

function baseOf(sym) {
  if (sym.startsWith('BINANCE:')) { const p = sym.slice(8); return p.replace(QUOTES_RE, '') || p; }
  return sym.replace(/^\^/, '').split(/[-.=]/)[0];
}
function hue(s) { let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) % 360; return h; }
function logoHtml(sym, cls = '') {
  const b = baseOf(sym);
  return `<span class="logo ${cls}" style="--h:${hue(b)}" data-l="${esc(b.slice(0, 1))}"><img src="api/logo?symbol=${encodeURIComponent(sym)}" alt="" loading="lazy" onerror="this.remove()"></span>`;
}
function flagSvg(color) {
  return `<svg class="flag" viewBox="0 0 12 14" style="color:${FLAGS[color] || color}"><path d="M2 1v12" stroke="currentColor" stroke-width="1.6"/><path d="M2.8 1.5h7.4L8.4 4.6l1.8 3.1H2.8z" fill="currentColor"/></svg>`;
}

async function loadWatch() {
  const [w, g] = await Promise.all([api('/watchlist'), api('/groups').catch(() => [])]);
  S.watch = w; S.groups = g; renderWatch();
}
function saveWatch() { api('/watchlist', { method: 'PUT', body: S.watch }).catch(() => {}); renderFavbar(); }
function saveGroups() { api('/groups', { method: 'PUT', body: S.groups }).catch(() => {}); }

function itemHtml(w) {
  const q = S.quotes[w.symbol];
  const c = q ? (q.change_pct >= 0 ? 'up' : 'down') : '';
  return `<li class="w-item ${w.symbol === S.symbol ? 'active' : ''}" data-sym="${esc(w.symbol)}">
    <span class="w-handle" title="Glisser pour déplacer">⋮⋮</span>
    ${logoHtml(w.symbol)}
    <div class="w-txt"><div class="w-sym">${w.flag ? flagSvg(w.flag) : ''}${esc(shortSym(w.symbol))}</div><div class="w-name">${esc(w.name)}</div></div>
    <div class="w-price">${q ? fmtShort(q.price) : '…'}</div>
    <div class="w-chg ${c}">${q ? fmtPct(q.change_pct) : ''}</div>
    <button class="w-star ${w.fav ? 'on' : ''}" data-star title="${w.fav ? 'Retirer des favoris' : 'Ajouter aux favoris'}">${w.fav ? '★' : '☆'}</button>
    <button class="w-more" data-more title="Options">⋯</button></li>`;
}

function renderWatch() {
  const ul = $('#watchList');
  if (!S.watch.length && !S.groups.length) {
    ul.innerHTML = '<li class="empty">Votre liste est vide.<br>Appuyez sur ＋ pour ajouter une crypto, une action ou un indice.</li>';
    renderFavbar(); return;
  }
  let html = S.watch.filter((w) => !w.group || !S.groups.some((g) => g.id === w.group)).map(itemHtml).join('');
  for (const g of S.groups) {
    const items = S.watch.filter((w) => w.group === g.id);
    const col = collapsed.has(g.id);
    html += `<li class="g-head ${col ? 'col' : ''}" data-gid="${esc(g.id)}">
      <span class="g-chev">▾</span><span class="g-name">${esc(g.name)}</span><span class="g-count">${items.length}</span>
      <button class="w-more" data-gmore title="Options du groupe">⋯</button></li>`;
    if (!col) html += items.length ? items.map(itemHtml).join('') : `<li class="g-empty" data-gempty="${esc(g.id)}">Glissez des symboles ici</li>`;
  }
  ul.innerHTML = html;
  renderFavbar();
}

// mise à jour des prix sans reconstruire la liste (évite de casser un glisser-déposer)
function updateWatchPrices(prev) {
  for (const li of $$('#watchList .w-item')) {
    const s = li.dataset.sym, q = S.quotes[s]; if (!q) continue;
    li.querySelector('.w-price').textContent = fmtShort(q.price);
    const ch = li.querySelector('.w-chg'); ch.textContent = fmtPct(q.change_pct); ch.className = 'w-chg ' + (q.change_pct >= 0 ? 'up' : 'down');
    if (prev[s] && prev[s].price !== q.price) {
      li.classList.remove('flash-up', 'flash-down'); void li.offsetWidth;
      li.classList.add(q.price > prev[s].price ? 'flash-up' : 'flash-down');
    }
  }
  renderFavbar();
}

function renderFavbar() {
  const favs = S.watch.filter((w) => w.fav);
  const bar = $('#favbar');
  document.body.classList.toggle('has-favs', favs.length > 0);
  bar.hidden = !favs.length;
  bar.innerHTML = favs.map((w) => {
    const q = S.quotes[w.symbol];
    return `<button class="fav ${w.symbol === S.symbol ? 'active' : ''}" data-sym="${esc(w.symbol)}">${logoHtml(w.symbol, 'sm')}<b>${esc(shortSym(w.symbol))}</b>${q ? `<span class="${q.change_pct >= 0 ? 'up' : 'down'}">${fmtPct(q.change_pct)}</span>` : ''}</button>`;
  }).join('');
}
$('#favbar').addEventListener('click', (e) => { const b = e.target.closest('[data-sym]'); if (b) loadSymbol(b.dataset.sym); });

$('#watchList').addEventListener('click', (e) => {
  if (dragW?.moved) return;
  const star = e.target.closest('[data-star]'), more = e.target.closest('[data-more]'), gmore = e.target.closest('[data-gmore]');
  const li = e.target.closest('[data-sym]'), gh = e.target.closest('.g-head');
  if (star && li) { e.stopPropagation(); toggleFav(li.dataset.sym); return; }
  if (more && li) { e.stopPropagation(); openItemMenu(li.dataset.sym, more); return; }
  if (gmore && gh) { e.stopPropagation(); openGroupMenu(gh.dataset.gid, gmore); return; }
  if (gh) { const id = gh.dataset.gid; collapsed.has(id) ? collapsed.delete(id) : collapsed.add(id); store.set('collapsed', [...collapsed]); renderWatch(); return; }
  if (li) { loadSymbol(li.dataset.sym); if (mobile()) setView('chart'); }
});
$('#watchList').addEventListener('contextmenu', (e) => {
  const li = e.target.closest('[data-sym]'), gh = e.target.closest('.g-head');
  if (li) { e.preventDefault(); openItemMenu(li.dataset.sym, null, e.clientX, e.clientY); }
  else if (gh) { e.preventDefault(); openGroupMenu(gh.dataset.gid, null, e.clientX, e.clientY); }
});
// appui long sur téléphone = menu
let pressT;
$('#watchList').addEventListener('touchstart', (e) => {
  const li = e.target.closest('[data-sym]'); if (!li || e.target.closest('.w-handle, button')) return;
  const t = e.touches[0];
  pressT = setTimeout(() => { navigator.vibrate?.(15); openItemMenu(li.dataset.sym, null, t.clientX, t.clientY); pressT = 'done'; }, 520);
}, { passive: true });
['touchend', 'touchmove', 'touchcancel'].forEach((ev) => $('#watchList').addEventListener(ev, (e) => {
  if (pressT === 'done' && ev === 'touchend') e.preventDefault();
  clearTimeout(pressT); pressT = null;
}));

function toggleFav(sym) {
  const w = S.watch.find((x) => x.symbol === sym); if (!w) return;
  w.fav = !w.fav; saveWatch(); renderWatch();
  toast(w.fav ? `★ ${esc(shortSym(sym))} ajouté aux favoris` : `${esc(shortSym(sym))} retiré des favoris`);
}

// ---------------------------------------------------------- menus contextuels
function openMenu(html, anchor, x, y, onClick) {
  closeMenu();
  const m = document.createElement('div'); m.className = 'ctx'; m.innerHTML = html; document.body.appendChild(m);
  const r = anchor ? anchor.getBoundingClientRect() : { left: x, right: x, top: y, bottom: y };
  const mw = m.offsetWidth, mh = m.offsetHeight;
  let left = anchor ? r.right - mw : x, top = r.bottom + 4;
  if (left + mw > innerWidth - 8) left = innerWidth - mw - 8;
  if (left < 8) left = 8;
  if (top + mh > innerHeight - 8) top = Math.max(8, r.top - mh - 4);
  m.style.left = left + 'px'; m.style.top = top + 'px';
  m.addEventListener('click', (e) => { const b = e.target.closest('[data-act]'); if (b) { e.stopPropagation(); onClick(b.dataset.act, b.dataset.v); } });
  setTimeout(() => document.addEventListener('pointerdown', menuOutside, true), 0);
}
function menuOutside(e) { if (!e.target.closest('.ctx')) closeMenu(); }
function closeMenu() { document.querySelector('.ctx')?.remove(); document.removeEventListener('pointerdown', menuOutside, true); }

function openItemMenu(sym, anchor, x, y) {
  const w = S.watch.find((i) => i.symbol === sym); if (!w) return;
  const flags = `<div class="ctx-flags"><button data-act="flag" data-v="" class="${!w.flag ? 'on' : ''}" title="Aucun">⊘</button>${Object.keys(FLAGS).map((k) => `<button data-act="flag" data-v="${k}" class="${w.flag === k ? 'on' : ''}">${flagSvg(k)}</button>`).join('')}</div>`;
  const groups = [`<button data-act="move" data-v="" class="${!w.group ? 'on' : ''}">Sans groupe</button>`]
    .concat(S.groups.map((g) => `<button data-act="move" data-v="${esc(g.id)}" class="${w.group === g.id ? 'on' : ''}">${esc(g.name)}</button>`))
    .concat(['<button data-act="newgroup">＋ Nouveau groupe…</button>']).join('');
  openMenu(`<div class="ctx-title">${logoHtml(sym, 'sm')} ${esc(shortSym(sym))}</div>
    <button data-act="fav">${w.fav ? '★ Retirer des favoris' : '☆ Ajouter aux favoris'}</button>
    <div class="ctx-label">Drapeau</div>${flags}
    <div class="ctx-label">Groupe</div>${groups}
    <div class="ctx-sep"></div>
    <button data-act="alarm">🔔 Créer une alarme</button>
    <button data-act="del" class="danger">✕ Retirer de la liste</button>`, anchor, x, y, (act, v) => {
    if (act === 'fav') { closeMenu(); toggleFav(sym); }
    if (act === 'flag') { w.flag = v; closeMenu(); saveWatch(); renderWatch(); }
    if (act === 'move') { w.group = v; moveToGroupEnd(w); closeMenu(); saveWatch(); renderWatch(); }
    if (act === 'newgroup') { closeMenu(); const g = newGroup(); if (g) { w.group = g.id; moveToGroupEnd(w); saveWatch(); renderWatch(); } }
    if (act === 'alarm') { closeMenu(); if (sym !== S.symbol) loadSymbol(sym).then(() => openAlarmDialog()); else openAlarmDialog(); if (mobile()) setView('chart'); }
    if (act === 'del') { closeMenu(); S.watch = S.watch.filter((i) => i.symbol !== sym); saveWatch(); renderWatch(); toast(`${esc(shortSym(sym))} retiré de la liste`); }
  });
}
function moveToGroupEnd(w) { S.watch = S.watch.filter((i) => i !== w); S.watch.push(w); }
function newGroup() {
  const name = prompt('Nom du nouveau groupe :', 'Nouveau groupe');
  if (!name || !name.trim()) return null;
  const g = { id: uid(), name: name.trim().slice(0, 40) };
  S.groups.push(g); saveGroups(); renderWatch(); return g;
}
function openGroupMenu(gid, anchor, x, y) {
  const i = S.groups.findIndex((g) => g.id === gid); if (i < 0) return;
  const g = S.groups[i];
  openMenu(`<div class="ctx-title">📁 ${esc(g.name)}</div>
    <button data-act="rename">✎ Renommer</button>
    ${i > 0 ? '<button data-act="up">↑ Monter le groupe</button>' : ''}
    ${i < S.groups.length - 1 ? '<button data-act="down">↓ Descendre le groupe</button>' : ''}
    <div class="ctx-sep"></div>
    <button data-act="del" class="danger">Supprimer le groupe</button>`, anchor, x, y, (act) => {
    closeMenu();
    if (act === 'rename') { const n = prompt('Nouveau nom :', g.name); if (n && n.trim()) { g.name = n.trim().slice(0, 40); saveGroups(); renderWatch(); } }
    if (act === 'up' || act === 'down') { const j = act === 'up' ? i - 1 : i + 1; [S.groups[i], S.groups[j]] = [S.groups[j], S.groups[i]]; saveGroups(); renderWatch(); }
    if (act === 'del') {
      if (!confirm(`Supprimer le groupe « ${g.name} » ? Ses symboles restent dans la liste, sans groupe.`)) return;
      S.groups.splice(i, 1); S.watch.forEach((w) => { if (w.group === gid) w.group = ''; });
      saveGroups(); saveWatch(); renderWatch();
    }
  });
}
$('#addGroupBtn').addEventListener('click', () => newGroup());

// ---------------------------------------------------------- glisser-déposer (souris et doigt)
let dragW = null;
$('#watchList').addEventListener('pointerdown', (e) => {
  const h = e.target.closest('.w-handle'); if (!h) return;
  const li = h.closest('.w-item'); e.preventDefault();
  const r = li.getBoundingClientRect();
  const ph = document.createElement('li'); ph.className = 'w-ph'; ph.style.height = r.height + 'px';
  li.after(ph);
  li.classList.add('dragging');
  Object.assign(li.style, { position: 'fixed', left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', zIndex: 50 });
  dragW = { li, ph, dy: e.clientY - r.top, moved: false, sym: li.dataset.sym };
  h.setPointerCapture(e.pointerId);
  const panel = $('#watchPanel');
  const move = (ev) => {
    dragW.moved = true;
    li.style.top = ev.clientY - dragW.dy + 'px';
    // défilement automatique près des bords
    const pr = panel.getBoundingClientRect();
    if (ev.clientY < pr.top + 40) panel.scrollTop -= 8; else if (ev.clientY > pr.bottom - 40) panel.scrollTop += 8;
    li.style.visibility = 'hidden';
    const el = document.elementFromPoint(ev.clientX, ev.clientY);
    li.style.visibility = '';
    const t = el && el.closest('#watchList > li');
    if (!t || t === ph || t === li) return;
    if (t.classList.contains('g-head') || t.classList.contains('g-empty')) { t.after(ph); return; }
    const tr = t.getBoundingClientRect();
    if (ev.clientY < tr.top + tr.height / 2) t.before(ph); else t.after(ph);
  };
  const up = () => {
    h.removeEventListener('pointermove', move); h.removeEventListener('pointerup', up); h.removeEventListener('pointercancel', up);
    if (dragW.moved) {
      // nouvel ordre d'après le DOM
      let group = ''; const order = [];
      for (const el of $('#watchList').children) {
        if (el.classList.contains('g-head')) group = el.dataset.gid;
        else if (el === ph) order.push([dragW.sym, group]);
        else if (el.classList.contains('w-item') && el !== li) order.push([el.dataset.sym, group]);
      }
      const bySym = new Map(S.watch.map((w) => [w.symbol, w]));
      const seen = new Set(); const next = [];
      for (const [s, g] of order) { const w = bySym.get(s); if (w) { w.group = g; next.push(w); seen.add(s); } }
      for (const w of S.watch) if (!seen.has(w.symbol)) next.push(w);   // symboles des groupes repliés
      S.watch = next; saveWatch();
    }
    renderWatch();
    setTimeout(() => (dragW = null), 0);
  };
  h.addEventListener('pointermove', move); h.addEventListener('pointerup', up); h.addEventListener('pointercancel', up);
});

async function refreshQuotes() {
  if (document.hidden) return;
  const syms = [...new Set([...S.watch.map((w) => w.symbol), S.symbol])];
  if (!syms.length) return;
  try {
    const q = await api(`/quotes?symbols=${encodeURIComponent(syms.join(','))}`);
    const prev = S.quotes; S.quotes = { ...S.quotes, ...q };
    updateWatchPrices(prev);
    updateHeaderQuote();
  } catch {}
}
function updateHeaderQuote() {
  const q = S.quotes[S.symbol];
  const last = S.bars[S.bars.length - 1];
  const price = q ? q.price : last?.close;
  $('#symPrice').textContent = price != null ? fmt(price, S.prec) + ' ' + curSym(q?.currency || S.currency) : '';
  $('#symChg').textContent = q ? fmtPct(q.change_pct) : '';
  $('#symChg').className = q ? (q.change_pct >= 0 ? 'up' : 'down') : '';
}

// ============================================================ recherche
const searchDlg = $('#searchDlg');
function openSearch() { searchDlg.showModal(); $('#searchInput').value = ''; $('#searchResults').innerHTML = ''; $('#searchInput').focus(); }
$('#symBtn').addEventListener('click', openSearch);
$('#addSymBtn').addEventListener('click', openSearch);
const KIND = { crypto: 'Crypto', action: 'Action', etf: 'ETF', indice: 'Indice', devise: 'Devise', future: 'Future', fonds: 'Fonds' };
let searchItems = [], searchSel = 0;
const doSearch = debounce(async (q) => {
  if (!q.trim()) { $('#searchResults').innerHTML = ''; return; }
  $('#searchResults').innerHTML = '<li class="empty">Recherche…</li>';
  try { searchItems = await api('/search?q=' + encodeURIComponent(q)); } catch { searchItems = []; }
  searchSel = 0; renderSearch();
}, 280);
function renderSearch() {
  $('#searchResults').innerHTML = searchItems.length ? searchItems.map((r, i) => `
    <li class="r-item ${i === searchSel ? 'sel' : ''}" data-i="${i}">
      <div class="r-sym">${logoHtml(r.symbol, 'sm')} ${esc(shortSym(r.symbol))}${S.watch.some((w) => w.symbol === r.symbol) ? ' <span class="dim small">· dans la liste</span>' : ''}</div>
      <div class="r-kind"><b>${esc(KIND[r.kind] || r.kind)}</b><br>${esc(r.exchange)}</div>
      <div class="r-name">${esc(r.name)}</div></li>`).join('') : '<li class="empty">Aucun résultat</li>';
}
$('#searchInput').addEventListener('input', (e) => doSearch(e.target.value));
$('#searchInput').addEventListener('keydown', (e) => {
  if (e.key === 'ArrowDown') { searchSel = Math.min(searchSel + 1, searchItems.length - 1); renderSearch(); e.preventDefault(); }
  if (e.key === 'ArrowUp') { searchSel = Math.max(searchSel - 1, 0); renderSearch(); e.preventDefault(); }
  if (e.key === 'Enter') { e.preventDefault(); if (searchItems[searchSel]) pickSearch(searchItems[searchSel]); }
});
$('#searchResults').addEventListener('click', (e) => { const li = e.target.closest('[data-i]'); if (li) pickSearch(searchItems[+li.dataset.i]); });
function pickSearch(r) {
  if (!S.watch.some((w) => w.symbol === r.symbol)) { S.watch.push({ symbol: r.symbol, name: r.name, group: '', flag: '', fav: false }); saveWatch(); renderWatch(); }
  searchDlg.close(); loadSymbol(r.symbol); refreshQuotes();
  if (mobile()) setView('chart');
}

// ============================================================ alarmes
const alarmDlg = $('#alarmDlg');
function openAlarmDialog(price) {
  const q = S.quotes[S.symbol]; const last = S.bars[S.bars.length - 1];
  const p = price ?? q?.price ?? last?.close;
  $('#alarmSym').textContent = `${shortSym(S.symbol)} — ${S.name}`;
  $('#alarmCur').textContent = `Prix actuel : ${fmt(q?.price ?? last?.close, S.prec)} ${curSym(S.currency)}`;
  $('#alarmPrice').value = p != null ? fmt(p, S.prec).replace(/\s| /g, ' ') : '';
  $('#alarmNote').value = '';
  alarmDlg.showModal(); $('#alarmPrice').select();
}
$('#alarmBtn').addEventListener('click', () => openAlarmDialog());
$('#newAlarmBtn2').addEventListener('click', () => { if (mobile()) setView('chart'); openAlarmDialog(); });
$('#alarmForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  const price = parsePrice($('#alarmPrice').value);
  if (!(price > 0)) { toast('Prix invalide'); return; }
  try {
    const a = await api('/alarms', { method: 'POST', body: { symbol: S.symbol, name: S.name, price, note: $('#alarmNote').value } });
    alarmDlg.close();
    toast(`🔔 Alarme créée : ${esc(shortSym(a.symbol))} ${a.direction === 'above' ? '≥' : '≤'} ${fmt(a.price, S.prec)}`);
    askNotifPermission();
    loadAlarms();
  } catch (err) { toast('⚠ ' + esc(err.message)); }
});

async function loadAlarms() {
  try {
    const r = await api('/alarms');
    const triggered = r.alarms.filter((a) => a.triggered_at);
    if (S.seenTriggered) {
      for (const a of triggered) if (!S.seenTriggered.has(a.id + a.triggered_at)) announceAlarm(a);
    }
    S.seenTriggered = new Set(triggered.map((a) => a.id + a.triggered_at));
    if (r.revision !== S.alarmRev) { S.alarmRev = r.revision; S.alarms = r.alarms; renderAlarms(); renderAlarmLines(); }
  } catch {}
}
function renderAlarms() {
  const act = S.alarms.filter((a) => a.active), done = S.alarms.filter((a) => !a.active).sort((a, b) => (b.triggered_at || 0) - (a.triggered_at || 0));
  $('#alarmCount').hidden = !act.length; $('#alarmCount').textContent = act.length;
  const item = (a) => {
    const when = a.triggered_at ? `Déclenchée le ${new Date(a.triggered_at * 1000).toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'short' })} à ${fmt(a.triggered_price)}` : `Créée le ${new Date(a.created_at * 1000).toLocaleDateString('fr-FR')}`;
    return `<li class="a-item ${a.active ? '' : 'done'}" data-sym="${esc(a.symbol)}">
      <div class="a-title">${logoHtml(a.symbol, 'sm')} ${esc(shortSym(a.symbol))} <span class="dim small">${esc(a.name)}</span></div>
      <div class="a-cond">${a.direction === 'above' ? '<span class="up">▲ monte au-dessus de</span>' : '<span class="down">▼ descend sous</span>'} <b>${fmt(a.price)}</b></div>
      <div class="a-meta">${esc(when)}${a.note ? ' · 📝 ' + esc(a.note) : ''}</div>
      <div class="a-actions">${a.active ? '' : `<button data-react="${a.id}" title="Réactiver">↻</button>`}<button data-adel="${a.id}" title="Supprimer">✕</button></div></li>`;
  };
  $('#alarmList').innerHTML = !S.alarms.length
    ? '<li class="empty">Aucune alarme.<br>Utilisez 🔔 en haut, ou l\'outil 🔔 puis cliquez un prix sur le graphique.</li>'
    : (act.length ? `<li class="a-section">Actives (${act.length})</li>` + act.map(item).join('') : '') +
      (done.length ? `<li class="a-section">Déclenchées</li>` + done.map(item).join('') : '');
}
$('#alarmList').addEventListener('click', async (e) => {
  const del = e.target.closest('[data-adel]'), re = e.target.closest('[data-react]');
  try {
    if (del) { e.stopPropagation(); await api('/alarms/' + del.dataset.adel, { method: 'DELETE' }); return loadAlarms(); }
    if (re) { e.stopPropagation(); await api(`/alarms/${re.dataset.react}/reactivate`, { method: 'POST' }); return loadAlarms(); }
  } catch (err) { return toast('⚠ ' + esc(err.message)); }
  const li = e.target.closest('[data-sym]');
  if (li && li.dataset.sym !== S.symbol) loadSymbol(li.dataset.sym);
  if (li && mobile()) setView('chart');
});
function renderAlarmLines() {
  if (!candleSeries) return;
  alarmLines.forEach((l) => candleSeries.removePriceLine(l)); alarmLines = [];
  for (const a of S.alarms) {
    if (!a.active || a.symbol !== S.symbol) continue;
    alarmLines.push(candleSeries.createPriceLine({ price: a.price, color: '#f0b429', lineWidth: 1, lineStyle: LWC.LineStyle.Dashed, axisLabelVisible: true, title: '🔔' }));
  }
}
function announceAlarm(a) {
  const verb = a.direction === 'above' ? 'a dépassé' : 'est passé sous';
  const msg = `${shortSym(a.symbol)} ${verb} ${fmt(a.price)} (prix : ${fmt(a.triggered_price)})`;
  toast('🔔 ' + esc(msg), 'alarm');
  beep();
  if ('Notification' in window && Notification.permission === 'granted') {
    navigator.serviceWorker?.getRegistration().then((reg) => reg ? reg.showNotification('Alarme Vigie', { body: msg, icon: 'icons/icon-192.png', tag: a.id }) : new Notification('Alarme Vigie', { body: msg }))
      .catch(() => {});
  }
}
function askNotifPermission() { if ('Notification' in window && Notification.permission === 'default') Notification.requestPermission(); }
function beep() {
  try {
    const ac = new (window.AudioContext || window.webkitAudioContext)();
    [0, 0.25, 0.5].forEach((t) => {
      const o = ac.createOscillator(), g = ac.createGain(); o.frequency.value = 880; o.connect(g); g.connect(ac.destination);
      g.gain.setValueAtTime(0.0001, ac.currentTime + t); g.gain.exponentialRampToValueAtTime(0.25, ac.currentTime + t + 0.02);
      g.gain.exponentialRampToValueAtTime(0.0001, ac.currentTime + t + 0.2); o.start(ac.currentTime + t); o.stop(ac.currentTime + t + 0.22);
    });
  } catch {}
}

// ============================================================ onglets & vues
$$('.tabs button').forEach((b) => b.addEventListener('click', () => showTab(b.dataset.tab)));
function showTab(t) {
  $$('.tabs button').forEach((b) => b.classList.toggle('active', b.dataset.tab === t));
  $('#watchPanel').hidden = t !== 'watch'; $('#alarmsPanel').hidden = t !== 'alarms';
}
function setView(v) {
  if (v === 'settings') { openSettings(); return; }
  document.body.classList.remove('view-watch', 'view-alarms');
  if (v !== 'chart') { document.body.classList.add('view-' + v); showTab(v); }
  $$('#bottomNav button').forEach((b) => b.classList.toggle('active', b.dataset.view === v));
  if (v === 'chart') scheduleDraw();
}
$('#bottomNav').addEventListener('click', (e) => { const b = e.target.closest('[data-view]'); if (b) setView(b.dataset.view); });

// ============================================================ réglages / Telegram
const settingsDlg = $('#settingsDlg');
async function openSettings() {
  $('#srvUrl').textContent = location.origin;
  settingsDlg.showModal();
  refreshTg();
}
async function refreshTg() {
  try {
    const t = await api('/telegram');
    const s = $('#tgStatus');
    s.className = 'status ' + (t.configured ? 'ok' : 'ko');
    s.textContent = t.configured ? `✅ Telegram configuré (bot ${t.token_hint}, conversation ${t.chat_id})` : (t.token_hint ? `Jeton enregistré (${t.token_hint}). Il reste à détecter la conversation.` : 'Telegram n\'est pas encore configuré.');
  } catch {}
}
$('#settingsBtn').addEventListener('click', openSettings);
$('#tgSave').addEventListener('click', async () => {
  const token = $('#tgToken').value.trim(); if (!token) return toast('Collez d\'abord le jeton');
  try { await api('/telegram', { method: 'PUT', body: { token } }); $('#tgToken').value = ''; toast('Jeton enregistré'); refreshTg(); } catch (e) { toast('⚠ ' + esc(e.message)); }
});
$('#tgDetect').addEventListener('click', async () => {
  try { const r = await api('/telegram/detect', { method: 'POST' }); toast(`Conversation trouvée${r.name ? ' : ' + esc(r.name) : ''} ✅`); refreshTg(); } catch (e) { toast('⚠ ' + esc(e.message)); }
});
$('#tgTest').addEventListener('click', async () => {
  try { await api('/telegram/test', { method: 'POST' }); toast('Message de test envoyé 📨'); } catch (e) { toast('⚠ ' + esc(e.message)); }
});
$('#logoutBtn').addEventListener('click', () => { store.set('code', ''); CODE = ''; settingsDlg.close(); showLogin(); });
settingsDlg.addEventListener('close', () => { if (mobile()) setView('chart'); });

// fermeture des dialogues
$$('[data-close]').forEach((b) => b.addEventListener('click', () => b.closest('dialog').close()));
$$('dialog').forEach((d) => d.addEventListener('click', (e) => { if (e.target === d) d.close(); }));

// ============================================================ démarrage
let started = false;
async function start() {
  if (started) { $('#app').hidden = false; return; }
  started = true;
  $('#app').hidden = false;
  renderTfs(); initChart();
  try { await loadWatch(); } catch { return; }
  await loadSymbol(S.symbol, S.tf);
  loadAlarms(); refreshQuotes();
  setInterval(refreshQuotes, 10000);
  setInterval(refreshCandles, 12000);
  setInterval(loadAlarms, 15000);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) { refreshQuotes(); refreshCandles(); loadAlarms(); } });
}

if ('serviceWorker' in navigator && window.isSecureContext) navigator.serviceWorker.register('sw.js').catch(() => {});

(async () => {
  if (!CODE) return showLogin();
  try { await api('/auth/check'); start(); } catch { /* showLogin déjà appelé si 401 */ if (!$('#login').hidden) return; toast('Serveur injoignable'); }
})();
})();
