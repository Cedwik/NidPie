/* NidPie — interface web (graphiques, dessins, liste de suivi, alarmes) */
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
  return p.toLocaleString(LOC, { minimumFractionDigits: d, maximumFractionDigits: d });
}
function fmtShort(p) { return fmt(p, Math.abs(p) >= 10000 ? 0 : decimalsFor(p)); }
// ---------- devise d'affichage : tous les montants du portefeuille sont convertis dans une seule devise (réglage par appareil)
const DISP_CURS = { EUR: '€', USD: '$', GBP: '£', CHF: 'CHF', CAD: 'CA$', AUD: 'A$', JPY: '¥', SEK: 'kr', NOK: 'kr', DKK: 'kr', PLN: 'zł' };
let DISP = (() => { try { const v = JSON.parse(localStorage.getItem('vigie_disp_cur')); return DISP_CURS[v] ? v : 'EUR'; } catch { return 'EUR'; } })();
// taux : 1 EUR = x devise (cotations Yahoo « EURUSD=X », « EURGBP=X »…)
function fxRate(cur) { return cur === 'EUR' ? 1 : S.quotes['EUR' + cur + '=X']?.price || null; }
function fxSymbols() {
  const need = new Set(['USD']);
  if (DISP !== 'EUR') need.add(DISP);
  for (const p of S.positions || []) { const c = S.quotes[p.symbol]?.currency; if (c && c !== 'EUR') need.add(c === 'GBp' ? 'GBP' : c); }
  return [...need].filter((c) => /^[A-Z]{3}$/.test(c)).map((c) => 'EUR' + c + '=X');
}
/** Montant en euros → texte dans la devise choisie (repli en euros si le taux n'est pas encore connu). */
function money(eur, dec = 2) {
  if (eur == null || !isFinite(eur)) return '—';
  const r = fxRate(DISP);
  const [v, c] = r ? [eur * r, DISP] : [eur, 'EUR'];
  const d = dec === 'auto' ? (Math.abs(v) >= 10000 ? 0 : decimalsFor(v)) : (c === 'JPY' ? 0 : dec);
  return fmt(v, d) + ' ' + DISP_CURS[c];
}
/** Ligne d'explication : quels taux de change sont utilisés. */
function fxNote() {
  const curs = new Set((S.positions || []).map((p) => S.quotes[p.symbol]?.currency).filter((c) => c && c !== DISP));
  if (!curs.size) return t('Montants en {0}.', DISP);
  const rate = (c) => { const a = fxRate(c === 'GBp' ? 'GBP' : c), b = fxRate(DISP); return a && b ? `${c === 'GBp' ? 'GBP' : c}/${DISP} ${fmt(b / a, 4)}` : null; };
  const list = [...curs].map(rate).filter(Boolean);
  return list.length ? t('Montants convertis en {0} au cours du jour ({1}).', DISP, list.join(', ')) : t('Montants convertis en {0} (taux en attente).', DISP);
}
function moneySigned(eur, dec = 2) { return (eur >= 0 ? '+' : '') + money(eur, dec); }
/** Montant dans la devise du symbole → texte dans la devise choisie. */
function moneyFrom(v, cur, dec = 'auto') { const e = toEur(v, cur); return e == null ? fmtShort(v) + ' ' + curSym(cur) : money(e, dec); }
function fmtPct(c) { const v = c.toFixed(2); return (c >= 0 ? '+' : '') + (LANG === 'fr' ? v.replace('.', ',') + ' %' : v + '%'); }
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
// ---------- annuler : la dernière suppression ou modification peut être défaite (bouton du message, ou Ctrl+Z)
let undoFn = null;
function undoable(msg, fn) {
  undoFn = fn;
  const el = $('#toast'); el.className = 'show undo';
  el.innerHTML = `<span>${msg}</span><button type="button" class="undo-btn">↶ ${esc(t('Annuler'))}</button>`;
  clearTimeout(toast._t); toast._t = setTimeout(() => { el.className = ''; undoFn = null; }, 7000);
}
function runUndo() {
  const fn = undoFn; if (!fn) return false;
  undoFn = null; $('#toast').className = ''; fn(); toast(t('Annulé'));
  return true;
}
document.addEventListener('click', (e) => { if (e.target.closest('#toast .undo-btn')) runUndo(); });
document.addEventListener('keydown', (e) => {
  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === 'z' && undoFn && !e.target.closest('input, textarea, [contenteditable]')) { e.preventDefault(); runUndo(); }
});
const snapPositions = () => JSON.parse(JSON.stringify(S.positions));
function undoPositions(before, msg) { undoable(msg, () => { S.positions = before; savePortfolio(); refreshQuotes(); }); }
function setPrivacy(on) {
  S.privacy = on; store.set('privacy', on);
  document.body.classList.toggle('privacy', on);
  const b = document.getElementById('privBtn'); if (b) { b.setAttribute('aria-pressed', on); b.title = t(on ? 'Afficher mes montants' : 'Masquer mes montants'); }
}
const PV = (html) => `<span class="pv">${html}</span>`;   // montant masqué en mode discret
const store = {
  get(k, d) { try { const v = localStorage.getItem('vigie_' + k); return v == null ? d : JSON.parse(v); } catch { return d; } },
  set(k, v) { try { localStorage.setItem('vigie_' + k, JSON.stringify(v)); } catch {} },
};

// ============================================================ thème (couleurs lues dans les variables CSS)
const T = {};
const _cv = document.createElement('canvas'); _cv.width = _cv.height = 1;
const _cx = _cv.getContext('2d', { willReadFrequently: true });
function cssHex(name) {
  const el = document.createElement('span'); el.style.color = `var(${name})`; el.style.display = 'none';
  document.body.appendChild(el); const c = getComputedStyle(el).color; el.remove();
  _cx.clearRect(0, 0, 1, 1); _cx.fillStyle = '#000'; _cx.fillStyle = c; _cx.fillRect(0, 0, 1, 1);
  const d = _cx.getImageData(0, 0, 1, 1).data;
  return '#' + [d[0], d[1], d[2]].map((x) => x.toString(16).padStart(2, '0')).join('');
}
function alpha(hex, a) { const n = parseInt(hex.slice(1), 16); return `rgba(${n >> 16},${(n >> 8) & 255},${n & 255},${a})`; }
function readTheme() {
  for (const k of ['bg', 'panel', 'panel2', 'text', 'dim', 'faint', 'sep', 'line', 'line-strong', 'accent', 'up', 'down']) T[k.replace('-', '_')] = cssHex('--' + k);
}
function chartOpts() {
  return {
    layout: { background: { type: 'solid', color: T.bg }, textColor: T.dim },
    grid: { vertLines: { color: T.sep }, horzLines: { color: T.sep } },
    crosshair: { vertLine: { color: T.faint, labelBackgroundColor: T.line_strong }, horzLine: { color: T.faint, labelBackgroundColor: T.line_strong } },
    rightPriceScale: { borderColor: T.line }, timeScale: { borderColor: T.line },
  };
}
function candleOpts() { return { upColor: T.up, downColor: T.down, wickUpColor: T.up, wickDownColor: T.down }; }
function volColor(b) { return alpha(b.close >= b.open ? T.up : T.down, 0.35); }
// applique un thème déjà posé sur la page à tous les graphiques
function applyChartTheme() {
  readTheme();
  if (!chart) return;
  chart.applyOptions(chartOpts()); candleSeries.applyOptions(candleOpts());
  volSeries.setData(volData());
  minis.forEach((m) => { m.chart.applyOptions(chartOpts()); m.series.applyOptions(candleOpts()); });
  buildIndicators(); scheduleDraw();
  if (phChart) { phChart.remove(); phChart = null; if (!$('#portHist').hidden) renderPortHistory(); }
  document.querySelector('meta[name=theme-color]').setAttribute('content', T.bg);
}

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
  tl: [],                 // chronologie commune (bougies + comparaisons)
  watch: [], groups: [], quotes: {}, alarms: [], alarmRev: -1, seenTriggered: null,
  drawings: [], selected: null, tool: 'cursor', pending: null, hover: null, drag: null,
  color: store.get('color', '#4c9cff'),
};

// paramètres d'URL (appli Android) : ?code=…&symbol=…
const QP = new URLSearchParams(location.search);
const IN_APP = QP.get('app') === 'android' || store.get('in_app', false);
if (QP.get('app') === 'android') store.set('in_app', true);
// jeton de l'appli Android : lu par son pont interne (plus jamais par ?code= dans l'adresse, qu'un lien piégé pourrait imposer)
if (IN_APP) { try { const c = window.NidPieApp?.code?.(); if (c && /^[\x21-\x7e]{4,200}$/.test(c)) { CODE = c; store.set('code', c); } } catch {} }
if (QP.get('symbol')) S.symbol = QP.get('symbol');
if (QP.has('code') || QP.has('symbol') || QP.has('app')) history.replaceState(null, '', location.pathname + location.hash);
if (IN_APP) document.body.classList.add('in-app');
// adresse en http (hors de l'ordinateur lui-même) : bandeau d'avertissement, le mot de passe circulerait en clair
if (location.protocol === 'http:' && !/^(localhost|127\.0\.0\.1|\[::1\])$/.test(location.hostname) && sessionStorage.getItem('http_warn_off') !== '1') {
  const b = document.createElement('div'); b.className = 'http-warn'; b.setAttribute('role', 'status');
  b.innerHTML = `<span>⚠ ${esc(t('Adresse non sécurisée (http) : ouvrez NidPie avec son adresse https, par exemple celle de Tailscale en .ts.net.'))}</span><button type="button" aria-label="${esc(t('Fermer'))}" title="${esc(t('Masquer jusqu\'à la fermeture de l\'onglet'))}">✕</button>`;
  b.querySelector('button').addEventListener('click', () => { try { sessionStorage.setItem('http_warn_off', '1'); } catch {} b.remove(); });
  document.body.prepend(b);
}
// dans l'appli Android, un téléchargement sur le serveur ne fait rien : on passe par GitHub, qui s'ouvre dans le navigateur du téléphone
if (IN_APP) document.querySelectorAll('a[href^="download/"]').forEach((a) => {
  a.href = 'https://github.com/Cedwik/NidPie/releases/latest/download/' + a.getAttribute('href').slice(9);
  a.removeAttribute('download'); a.target = '_blank'; a.rel = 'noopener';
});

// ============================================================ connexion
// trois façons d'entrer : identifiant + mot de passe, création de compte, ou code d'accès du serveur (propriétaire)
let loginMode = store.get('login_mode', 'login');
function setLoginMode(m) {
  loginMode = m; $('#loginErr').textContent = '';
  $$('#loginSeg button').forEach((b) => b.classList.toggle('active', b.dataset.m === m));
  $$('.login-fields').forEach((f) => { f.hidden = !f.dataset.for.split(' ').includes(m); });
  $('#loginPass').autocomplete = m === 'signup' ? 'new-password' : 'current-password';
  $('#loginGo').textContent = t(m === 'signup' ? 'Créer mon compte' : m === 'code' ? 'Entrer' : 'Se connecter');
  (m === 'code' ? $('#loginCode') : $('#loginUser')).focus();
}
async function showLogin() {
  $('#app').hidden = true; $('#login').hidden = false;
  try { const c = await (await fetch('api/account/config')).json(); $('#signupTab').hidden = !c.open_signup; if (!c.open_signup && loginMode === 'signup') loginMode = 'login'; } catch {}
  setLoginMode(loginMode);
}
$('#loginSeg').addEventListener('click', (e) => { const b = e.target.closest('[data-m]'); if (b) setLoginMode(b.dataset.m); });
async function enterWith(token) {
  CODE = token;
  const r = await api('/auth/check'); S.version = r.version; S.buildDate = r.build_date;
  store.set('code', CODE); store.set('login_mode', loginMode);
  if (started) { location.reload(); return; }   // changement de compte : on repart de zéro pour ne rien garder de l'autre compte
  $('#login').hidden = true; $('#loginPass').value = ''; $('#loginPass2').value = ''; $('#loginCode').value = '';
  start();
}
$('#loginForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  const err = (m) => { $('#loginErr').textContent = m; };
  try {
    if (loginMode === 'code') {
      CODE = $('#loginCode').value.trim();
      try { await enterWith(CODE); } catch { err(t('Code incorrect.')); }
      return;
    }
    const username = $('#loginUser').value.trim(), password = $('#loginPass').value;
    if (!username || !password) return err(t('Indiquez votre identifiant et votre mot de passe.'));
    if (loginMode === 'signup' && password !== $('#loginPass2').value) return err(t('Les deux mots de passe ne sont pas identiques.'));
    $('#loginGo').disabled = true;
    const r = await fetch('api/account/' + (loginMode === 'signup' ? 'register' : 'login'), { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ username, password, device: navigator.userAgent.includes('Android') ? 'Android' : 'Navigateur' }) });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) return err(t(d.error || 'Erreur ' + r.status));
    await enterWith(d.token);
  } catch (x) { err(x.message); } finally { $('#loginGo').disabled = false; }
});

// ============================================================ graphique
let chart, candleSeries, volSeries, alarmLines = [];
function initChart() {
  readTheme();
  chart = LWC.createChart($('#chart'), {
    autoSize: true,
    layout: { background: { type: 'solid', color: T.bg }, textColor: T.dim, fontFamily: 'Inter, Segoe UI, system-ui, sans-serif', fontSize: 11, attributionLogo: false /* crédit TradingView affiché dans « À propos » et en bas de l'accueil, comme le demande la licence */ },
    grid: { vertLines: { color: T.sep }, horzLines: { color: T.sep } },
    crosshair: { mode: LWC.CrosshairMode.Normal, vertLine: { color: T.faint, labelBackgroundColor: T.line_strong }, horzLine: { color: T.faint, labelBackgroundColor: T.line_strong } },
    rightPriceScale: { borderColor: T.line },
    timeScale: { borderColor: T.line, timeVisible: true, secondsVisible: false, rightOffset: 10 },
    localization: { locale: LOC, priceFormatter: (p) => fmt(p, S.prec) },
  });
  candleSeries = chart.addSeries(LWC.CandlestickSeries, {
    ...candleOpts(), borderVisible: false,
  });
  candleSeries.priceScale().applyOptions({ scaleMargins: { top: 0.08, bottom: 0.2 } });
  volSeries = chart.addSeries(LWC.HistogramSeries, { priceScaleId: 'vol', priceFormat: { type: 'volume' }, lastValueVisible: false, priceLineVisible: false });
  chart.priceScale('vol').applyOptions({ scaleMargins: { top: 0.84, bottom: 0 } });

  chart.timeScale().subscribeVisibleLogicalRangeChange((r) => { scheduleDraw(); checkMore(r); });
  chart.subscribeCrosshairMove((p) => { S.hover = p.point && p.logical != null ? p.point : null; updateLegend(p); scheduleDraw(); });
  chart.subscribeClick(onChartClick);

  const wrap = $('#chartWrap');
  new ResizeObserver(() => { sizeOverlay(); scheduleDraw(); }).observe(wrap);
  ['wheel', 'pointermove', 'pointerup', 'touchmove'].forEach((ev) => wrap.addEventListener(ev, scheduleDraw, { passive: true }));
  wrap.addEventListener('pointerdown', onPointerDown, true);   // phase de capture : avant le graphique
  sizeOverlay();
}

async function loadSymbol(symbol, tf = S.tf) {
  if (!$('#home').hidden) showHome(false);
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
    S.bars = mapBars(c.candles);
    const last = S.bars[S.bars.length - 1];
    S.prec = decimalsFor(last ? last.close : 1);
    candleSeries.applyOptions({ priceFormat: { type: 'price', precision: S.prec, minMove: 1 / 10 ** S.prec } });
    candleSeries.setData(S.bars);
    volSeries.setData(volData());
    S.more = { loading: false, done: false };
    const nVis = { '1M': 120, '3M': 80, '1w': 200 }[tf] || (mobile() ? 90 : 160);
    chart.timeScale().setVisibleLogicalRange({ from: Math.max(-4, S.bars.length - nVis), to: S.bars.length + 8 });
    S.drawings = Array.isArray(dr) ? dr : [];
    $('#symName').textContent = shortSym(symbol);
    $('#symLogo').innerHTML = logoHtml(symbol, 'sm');
    rebuildTimeline();
    updateHeaderQuote(); buildIndicators(); renderAlarmLines(); scheduleDraw(); loadNote();
    loadCompare();
  } catch (e) {
    toast('⚠ ' + esc(e.message));
  } finally { $('#loading').hidden = true; }
}

// Aligne l'heure des bougies (ex. actions à 15h30 vs cryptos à minuit) pour pouvoir les superposer
function alignT(t) { const st = Math.min(TF_SEC[S.tf] || 86400, 86400); return t - (((t % st) + st) % st); }
function mapBars(candles) {
  const out = [];
  for (const k of candles) {
    const b = { ...k, time: alignT(k.time) + TZ };
    const l = out[out.length - 1];
    if (l && l.time === b.time) { l.high = Math.max(l.high, b.high); l.low = Math.min(l.low, b.low); l.close = b.close; l.volume += b.volume; }
    else out.push(b);
  }
  return out;
}
// chronologie commune (bougies principales + courbes comparées) pour convertir temps <-> position
function rebuildTimeline() {
  const set = new Set(S.bars.map((b) => b.time));
  for (const c of Object.values(cmpSeries)) for (const b of c.bars) set.add(b.time);
  S.tl = [...set].sort((a, b) => a - b);
}
function volData() { return S.bars.map((b) => ({ time: b.time, value: b.volume, color: volColor(b) })); }

// ---------- historique plus ancien : chargé quand on fait défiler vers la gauche
S.more = { loading: false, done: false };
function checkMore(r) {
  if (!r || S.more.loading || S.more.done || !S.bars.length) return;
  if (r.from < 30) loadMore();
}
async function loadMore() {
  const sym = S.symbol, tf = S.tf;
  S.more.loading = true; showHint('Chargement de l\'historique…');
  try {
    const c = await api(`/candles?symbol=${encodeURIComponent(sym)}&tf=${tf}&before=${S.bars[0].time - TZ}`);
    if (sym !== S.symbol || tf !== S.tf) return;
    const older = mapBars(c.candles).filter((b) => b.time < S.bars[0].time);
    if (!older.length) { S.more.done = true; return; }
    const r = chart.timeScale().getVisibleLogicalRange();
    const oldFirst = S.tl[0];
    S.bars = older.concat(S.bars);
    candleSeries.setData(S.bars); volSeries.setData(volData()); refreshIndicators();
    // les courbes comparées suivent
    await Promise.all(Object.entries(cmpSeries).map(async ([cs, x]) => {
      if (!x.bars.length) return;
      try {
        const o = await api(`/candles?symbol=${encodeURIComponent(cs)}&tf=${tf}&before=${x.bars[0].time - TZ}`);
        const ob = mapBars(o.candles).filter((b) => b.time < x.bars[0].time);
        if (ob.length) { x.bars = ob.concat(x.bars); x.s.setData(x.bars.map((b) => ({ time: b.time, value: b.close }))); }
      } catch {}
    }));
    rebuildTimeline();
    const shift = S.tl.indexOf(oldFirst);
    if (r && shift > 0) chart.timeScale().setVisibleLogicalRange({ from: r.from + shift, to: r.to + shift });
  } catch { S.more.done = true; }
  finally { S.more.loading = false; if (S.tool === 'cursor') showHint(''); scheduleDraw(); }
}

async function refreshCandles() {
  if (!S.bars.length || document.hidden) return;
  const sym = S.symbol, tf = S.tf;
  try {
    const c = await api(`/candles?symbol=${encodeURIComponent(sym)}&tf=${tf}`);
    if (sym !== S.symbol || tf !== S.tf) return;
    const lastT = S.bars[S.bars.length - 1].time;
    for (const b of mapBars(c.candles)) {
      if (b.time < lastT) continue;
      candleSeries.update(b);
      volSeries.update({ time: b.time, value: b.volume, color: volColor(b) });
      if (b.time === S.bars[S.bars.length - 1].time) S.bars[S.bars.length - 1] = b; else S.bars.push(b);
    }
    refreshIndicators();
    for (const [cs, x] of Object.entries(cmpSeries)) {
      if (!x.bars.length) continue;
      try {
        const o = await api(`/candles?symbol=${encodeURIComponent(cs)}&tf=${tf}`);
        const lt = x.bars[x.bars.length - 1].time;
        for (const b of mapBars(o.candles)) {
          if (b.time < lt) continue;
          x.s.update({ time: b.time, value: b.close });
          if (b.time === x.bars[x.bars.length - 1].time) x.bars[x.bars.length - 1] = b; else x.bars.push(b);
        }
      } catch {}
    }
    rebuildTimeline(); updateLegend({});
  } catch {}
}

function updateLegend(p) {
  const bar = (p && p.seriesData && p.seriesData.get(candleSeries)) || S.bars[S.bars.length - 1];
  const name = esc(S.name || shortSym(S.symbol));
  const tfl = TFS.find((t) => t[0] === S.tf)?.[1] ?? S.tf;
  if (!bar) { $('#legend').innerHTML = `<div class="t">${name} · ${tfl}</div>`; return; }
  const c = bar.close >= bar.open ? 'up' : 'down';
  $('#legend').innerHTML = `<div class="t">${name} · ${tfl} · <span class="dim">${esc(curSym(S.currency))}</span></div>
    <div>O <b class="${c}">${fmt(bar.open, S.prec)}</b> H <b class="${c}">${fmt(bar.high, S.prec)}</b> ${LANG === 'en' ? 'L' : 'B'} <b class="${c}">${fmt(bar.low, S.prec)}</b> C <b class="${c}">${fmt(bar.close, S.prec)}</b></div>${indLegend()}${cmpLegend()}`;
}

function renderTfs() {
  $('#tfs').innerHTML = TFS.map(([v, l]) => `<button data-tf="${v}" class="${v === S.tf ? 'active' : ''}">${l}</button>`).join('');
}
$('#tfs').addEventListener('click', (e) => { const b = e.target.closest('button'); if (b && b.dataset.tf !== S.tf) loadSymbol(S.symbol, b.dataset.tf); });

// ============================================================ conversions temps / logique
function timeToLogical(t) {
  const b = S.tl, n = b.length, step = TF_SEC[S.tf];
  if (!n) return null;
  if (t <= b[0]) return (t - b[0]) / step;
  if (t >= b[n - 1]) return n - 1 + (t - b[n - 1]) / step;
  let lo = 0, hi = n - 1;
  while (hi - lo > 1) { const m = (lo + hi) >> 1; if (b[m] <= t) lo = m; else hi = m; }
  return lo + (t - b[lo]) / (b[hi] - b[lo]);
}
function logicalToTime(l) {
  const b = S.tl, n = b.length, step = TF_SEC[S.tf];
  if (l <= 0) return b[0] + l * step;
  if (l >= n - 1) return b[n - 1] + (l - (n - 1)) * step;
  const i = Math.floor(l), f = l - i;
  return b[i] + f * (b[i + 1] - b[i]);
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
  const p0 = chart.panes()[0];
  return { w: w - candleSeries.priceScale().width(), h: p0 ? p0.getHeight() : h - chart.timeScale().height() };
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
function handle(x, y) { ctx.setLineDash([]); ctx.fillStyle = T.bg; ctx.beginPath(); ctx.arc(x, y, isTouch ? 7 : 5, 0, 7); ctx.fill(); ctx.lineWidth = 2; ctx.stroke(); }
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
// logo introuvable : on laisse les initiales (gestionnaire global, la politique de sécurité interdit onerror="…")
document.addEventListener('error', (e) => { if (e.target.tagName === 'IMG' && e.target.parentElement?.classList.contains('logo')) e.target.remove(); }, true);
function hue(s) { let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) % 360; return h; }
function logoHtml(sym, cls = '') {
  const b = baseOf(sym);
  return `<span class="logo ${cls}" style="--h:${hue(b)}" data-l="${esc(b.slice(0, 1))}"><img src="api/logo?symbol=${encodeURIComponent(sym)}" alt="" loading="lazy"></span>`;
}
function flagSvg(color) {
  if (!FLAGS[color]) return '';   // seules les couleurs connues (rien d'autre n'entre dans l'attribut style)
  return `<svg class="flag" viewBox="0 0 12 14" style="color:${FLAGS[color]}"><path d="M2 1v12" stroke="currentColor" stroke-width="1.6"/><path d="M2.8 1.5h7.4L8.4 4.6l1.8 3.1H2.8z" fill="currentColor"/></svg>`;
}

async function loadWatch() {
  const [w, g] = await Promise.all([api('/watchlist'), api('/groups').catch(() => [])]);
  S.watch = w; S.groups = g; renderWatch();
}
function saveWatch() { api('/watchlist', { method: 'PUT', body: S.watch }).catch(() => {}); renderFavbar(); if (!$('#agendaPanel').hidden) loadAgenda(); }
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
  $('#watchList').classList.toggle('sorted', S.sort !== 'manual');
  let html = sortItems(S.watch.filter((w) => !w.group || !S.groups.some((g) => g.id === w.group))).map(itemHtml).join('');
  for (const g of S.groups) {
    const items = S.watch.filter((w) => w.group === g.id);
    const col = collapsed.has(g.id);
    html += `<li class="g-head ${col ? 'col' : ''}" data-gid="${esc(g.id)}">
      <span class="g-chev">▾</span><span class="g-name">${esc(g.name)}</span><span class="g-count">${items.length}</span>
      <button class="w-more" data-gmore title="Options du groupe">⋯</button></li>`;
    if (!col) html += items.length ? sortItems(items).map(itemHtml).join('') : `<li class="g-empty" data-gempty="${esc(g.id)}">Glissez des symboles ici</li>`;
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

// ce qu'affichent les favoris du haut : prix actuel (par défaut), variation du jour, ou les deux
const FAV_SHOW = ['price', 'pct', 'both'];
function favShow() { const v = store.get('fav_show', 'price'); return FAV_SHOW.includes(v) ? v : 'price'; }
function renderFavbar() {
  const favs = S.watch.filter((w) => w.fav);
  const bar = $('#favbar');
  document.body.classList.toggle('has-favs', favs.length > 0);
  bar.hidden = !favs.length;
  bar.innerHTML = favs.map((w) => {
    const q = S.quotes[w.symbol];
    const mode = favShow(), cls = q && q.change_pct >= 0 ? 'up' : 'down';
    const val = !q ? '' : mode === 'pct' ? `<span class="${cls}">${fmtPct(q.change_pct)}</span>`
      : `<span class="${cls} fav-px">${q.price != null ? fmtShort(q.price) : ''}</span>${mode === 'both' ? `<span class="${cls} fav-pc">${fmtPct(q.change_pct)}</span>` : ''}`;
    return `<button class="fav ${w.symbol === S.symbol ? 'active' : ''}" data-sym="${esc(w.symbol)}">${logoHtml(w.symbol, 'sm')}<b>${esc(shortSym(w.symbol))}</b>${val}</button>`;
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
  if (dragW || press0) { e.preventDefault(); return; }   // appui long au doigt = déplacer, pas le menu
  const li = e.target.closest('[data-sym]'), gh = e.target.closest('.g-head');
  if (li) { e.preventDefault(); openItemMenu(li.dataset.sym, null, e.clientX, e.clientY); }
  else if (gh) { e.preventDefault(); openGroupMenu(gh.dataset.gid, null, e.clientX, e.clientY); }
});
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
    if (act === 'del') { closeMenu(); const before = S.watch.slice(); S.watch = S.watch.filter((i) => i.symbol !== sym); saveWatch(); renderWatch(); undoable(esc(t('{0} retiré de la liste', shortSym(sym))), () => { S.watch = before; saveWatch(); renderWatch(); renderHome(); }); }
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

// ---------------------------------------------------------- glisser-déposer : poignée à la souris, appui long au doigt
let dragW = null;
function dragBegin(li, y) {
  const r = li.getBoundingClientRect();
  const ph = document.createElement('li'); ph.className = 'w-ph'; ph.style.height = r.height + 'px';
  li.after(ph);
  li.classList.add('dragging');
  Object.assign(li.style, { position: 'fixed', left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', zIndex: 50 });
  dragW = { li, ph, dy: y - r.top, moved: false, sym: li.dataset.sym };
}
function dragMove(x, y) {
  const { li, ph } = dragW; dragW.moved = true;
  li.style.top = y - dragW.dy + 'px';
  // défilement automatique près des bords (liste ou page, selon ce qui défile)
  const panel = $('#watchPanel'), scroller = panel.scrollHeight > panel.clientHeight + 4 ? panel : document.scrollingElement;
  const pr = scroller === panel ? panel.getBoundingClientRect() : { top: 0, bottom: innerHeight };
  if (y < pr.top + 60) scroller.scrollTop -= 10; else if (y > pr.bottom - 90) scroller.scrollTop += 10;
  li.style.visibility = 'hidden';
  const el = document.elementFromPoint(x, y);
  li.style.visibility = '';
  const t = el && el.closest('#watchList > li');
  if (!t || t === ph || t === li) return;
  if (t.classList.contains('g-head') || t.classList.contains('g-empty')) { t.after(ph); return; }
  const tr = t.getBoundingClientRect();
  if (y < tr.top + tr.height / 2) t.before(ph); else t.after(ph);
}
function dragEnd() {
  if (!dragW) return;
  const { li, ph } = dragW;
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
}
// souris (et stylet) : par la poignée ⋮
$('#watchList').addEventListener('pointerdown', (e) => {
  if (e.pointerType === 'touch') return;
  const h = e.target.closest('.w-handle'); if (!h) return;
  e.preventDefault();
  dragBegin(h.closest('.w-item'), e.clientY);
  h.setPointerCapture(e.pointerId);
  const move = (ev) => dragMove(ev.clientX, ev.clientY);
  const up = () => { h.removeEventListener('pointermove', move); h.removeEventListener('pointerup', up); h.removeEventListener('pointercancel', up); dragEnd(); };
  h.addEventListener('pointermove', move); h.addEventListener('pointerup', up); h.addEventListener('pointercancel', up);
});
// doigt : appui long sur une ligne (ou tout de suite sur la poignée) puis glisser ; le menu reste sur « ⋯ »
let pressT = null, press0 = null;
$('#watchList').addEventListener('touchstart', (e) => {
  const li = e.target.closest('.w-item'); if (!li || $('#watchList').classList.contains('sorted')) return;
  if (e.target.closest('button') && !e.target.closest('.w-handle')) return;
  const t = e.touches[0]; press0 = { x: t.clientX, y: t.clientY, li };
  const go = () => { pressT = null; navigator.vibrate?.(15); dragBegin(li, press0.y); };
  if (e.target.closest('.w-handle')) go(); else pressT = setTimeout(go, 380);
}, { passive: true });
$('#watchList').addEventListener('touchmove', (e) => {
  const t = e.touches[0];
  if (dragW) { e.preventDefault(); dragMove(t.clientX, t.clientY); return; }
  if (pressT && press0 && Math.hypot(t.clientX - press0.x, t.clientY - press0.y) > 8) { clearTimeout(pressT); pressT = null; }   // c'est un défilement
}, { passive: false });
['touchend', 'touchcancel'].forEach((ev) => $('#watchList').addEventListener(ev, (e) => {
  clearTimeout(pressT); pressT = null; setTimeout(() => (press0 = null), 50);
  if (dragW) { if (ev === 'touchend') e.preventDefault(); dragEnd(); }
}));

async function refreshQuotes() {
  if (document.hidden) return;
  const syms = [...new Set([...S.watch.map((w) => w.symbol), S.symbol, ...(S.positions || []).map((p) => p.symbol), ...virtSyms(), ...((S.positions || []).length || DISP !== 'EUR' ? fxSymbols() : [])])];
  if (!syms.length) return;
  try {
    const q = await api(`/quotes?symbols=${encodeURIComponent(syms.join(','))}`);
    const prev = S.quotes; S.quotes = { ...S.quotes, ...q };
    updateWatchPrices(prev);
    updateHeaderQuote();
    if (S.sort !== 'manual' && !dragW) renderWatch();
    if (!$('#portPanel').hidden) renderPortfolio();
    if (!$('#home').hidden) renderHome();
  } catch {}
}
function updateHeaderQuote() {
  const q = S.quotes[S.symbol];
  const last = S.bars[S.bars.length - 1];
  const price = q ? q.price : last?.close;
  $('#symPrice').textContent = price != null ? fmt(price, S.prec) + ' ' + curSym(q?.currency || S.currency) : '';
  $('#symChg').textContent = q ? fmtPct(q.change_pct) : '';
  $('#symChg').className = q ? (q.change_pct >= 0 ? 'up' : 'down') : '';
  updateTitle();
}
// titre de l'onglet : suit la page affichée (graphique : symbole, prix et variation, comme TradingView)
const PAGE_TITLE = { virt: 'Portefeuilles virtuels', senti: 'Sentiment du marché', market: "Le marché aujourd'hui", port: 'Portefeuille', alarms: 'Alarmes', agenda: 'Agenda', plats: 'Mes plateformes', guide: "Guide d'utilisation" };
const VIEW_TITLE = { watch: 'Liste de suivi', alarms: 'Alarmes', port: 'Portefeuille', notes: 'Notes', agenda: 'Agenda' };
function updateTitle() {
  let name;
  if (!$('#home').hidden) name = t(S.homePage ? PAGE_TITLE[S.homePage] : "Vue d'ensemble");
  else {
    const v = mobile() && (document.body.className.match(/view-(watch|alarms|port|notes|agenda)/) || [])[1];
    if (v) name = t(VIEW_TITLE[v]);
    else if (S.symbol) {
      const q = S.quotes[S.symbol], last = S.bars?.[S.bars.length - 1];
      const price = q ? q.price : last?.close;
      name = [shortSym(S.symbol), price != null ? fmt(price, S.prec) : '', q ? fmtPct(q.change_pct) : ''].filter(Boolean).join(' ');
    }
  }
  const title = name ? name + ' · NidPie' : 'NidPie';
  if (document.title !== title) document.title = title;
}

// ============================================================ recherche
const searchDlg = $('#searchDlg');
searchDlg.addEventListener('close', () => setTimeout(() => (searchTarget = null), 0));
function openSearch() { searchDlg.showModal(); $('#searchInput').placeholder = 'Rechercher : bitcoin, NVDA, apple, S&P 500…'; $('#searchInput').value = ''; $('#searchResults').innerHTML = ''; $('#searchInput').focus(); }
$('#symBtn').addEventListener('click', openSearch);
$('#addSymBtn').addEventListener('click', openSearch);
const KIND = { crypto: 'Crypto', action: 'Action', etf: 'ETF', indice: 'Indice', devise: 'Devise', future: 'Contrat à terme', fonds: 'Fonds', 'matière première': 'Matière première' };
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
      <div class="r-kind"><b>${esc(t(KIND[r.kind] || r.kind))}</b><br>${esc(r.exchange)}</div>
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
  if (searchTarget === 'compare') {
    searchTarget = null; searchDlg.close();
    if (r.symbol === S.symbol) return toast('C\'est déjà le symbole affiché');
    if (S.compare.includes(r.symbol)) return;
    if (S.compare.length >= 3) return toast('3 comparaisons maximum');
    S.compare.push(r.symbol); store.set('compare', S.compare); loadCompare();
    return;
  }
  if (searchTarget !== null) {
    const i = searchTarget; searchTarget = null; searchDlg.close();
    if (MINIS[i]) { MINIS[i].symbol = r.symbol; store.set('minis', MINIS); const m = minis.find((x) => x.i === i); if (m) loadMini(m); }
    return;
  }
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
  setAlarmKind('price');
  alarmDlg.showModal(); $('#alarmPrice').select();
}
$('#alarmBtn').addEventListener('click', () => openAlarmDialog());
$('#newAlarmBtn2').addEventListener('click', () => { if (mobile()) setView('chart'); openAlarmDialog(); });
let alarmKind = 'price';
function setAlarmKind(k) {
  alarmKind = k;
  $$('#alarmKind button').forEach((b) => b.classList.toggle('active', b.dataset.k === k));
  $$('#alarmForm .k-price').forEach((el) => (el.hidden = k !== 'price'));
  $$('#alarmForm .k-pct').forEach((el) => (el.hidden = k !== 'pct'));
}
$('#alarmKind').addEventListener('click', (e) => { const b = e.target.closest('[data-k]'); if (b) setAlarmKind(b.dataset.k); });
function alarmCond(a) {
  if (a.kind === 'pct') {
    const t = { up: '<span class="up">▲ hausse ≥</span>', down: '<span class="down">▼ baisse ≥</span>' }[a.direction] || '<span style="color:var(--accent)">⇅ variation ≥ ±</span>';
    return `${t} <b>${LANG === 'fr' ? String(a.pct).replace('.', ',') + ' %' : a.pct + '%'}</b>`;
  }
  return `${a.direction === 'above' ? '<span class="up">▲ monte au-dessus de</span>' : '<span class="down">▼ descend sous</span>'} <b>${fmt(a.price)}</b>`;
}
$('#alarmForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  let body;
  if (alarmKind === 'pct') {
    const pct = parsePrice($('#alarmPct').value);
    if (!(pct > 0)) { toast('Pourcentage invalide'); return; }
    body = { symbol: S.symbol, name: S.name, kind: 'pct', pct, direction: $('#alarmDir').value, note: $('#alarmNote').value };
  } else {
    const price = parsePrice($('#alarmPrice').value);
    if (!(price > 0)) { toast('Prix invalide'); return; }
    body = { symbol: S.symbol, name: S.name, price, note: $('#alarmNote').value };
  }
  try {
    const a = await api('/alarms', { method: 'POST', body });
    alarmDlg.close();
    toast(`🔔 Alarme créée : ${esc(shortSym(a.symbol))} — ${alarmCond(a).replace(/<[^>]+>/g, '')}`);
    askNotifPermission();
    loadAlarms();
  } catch (err) { toast('⚠ ' + esc(err.message)); }
});

async function deleteAlarm(id) {
  const a = S.alarms.find((x) => x.id === id);
  try { await api('/alarms/' + id, { method: 'DELETE' }); } catch (err) { return toast('⚠ ' + esc(err.message)); }
  await loadAlarms(); renderHome();
  if (a) undoable(esc(t('Alarme {0} supprimée', shortSym(a.symbol))), async () => {
    const body = { symbol: a.symbol, name: a.name, note: a.note || '' };
    if (a.kind === 'pct') Object.assign(body, { kind: 'pct', pct: a.pct, direction: a.direction }); else body.price = a.price;
    try { await api('/alarms', { method: 'POST', body }); } catch (err) { toast('⚠ ' + esc(err.message)); }
    await loadAlarms(); renderHome();
  });
}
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
    const when = a.triggered_at ? `Déclenchée le ${new Date(a.triggered_at * 1000).toLocaleString(LOC, { dateStyle: 'short', timeStyle: 'short' })} à ${fmt(a.triggered_price)}` : `Créée le ${new Date(a.created_at * 1000).toLocaleDateString(LOC)}`;
    return `<li class="a-item ${a.active ? '' : 'done'}" data-sym="${esc(a.symbol)}">
      <div class="a-title">${logoHtml(a.symbol, 'sm')} ${esc(shortSym(a.symbol))} <span class="dim small">${esc(a.name)}</span></div>
      <div class="a-cond">${alarmCond(a)}</div>
      <div class="a-meta">${esc(when)}${a.note ? ' · 📝 ' + esc(a.note) : ''}</div>
      <div class="a-actions">${a.active ? '' : `<button data-react="${esc(a.id)}" title="Réactiver">↻</button>`}<button data-adel="${esc(a.id)}" title="Supprimer">✕</button></div></li>`;
  };
  $('#alarmList').innerHTML = !S.alarms.length
    ? '<li class="empty">Aucune alarme.<br>Utilisez 🔔 en haut, ou l\'outil 🔔 puis cliquez un prix sur le graphique.</li>'
    : (act.length ? `<li class="a-section">Actives (${act.length})</li>` + act.map(item).join('') : '') +
      (done.length ? `<li class="a-section">Déclenchées</li>` + done.map(item).join('') : '');
}
$('#alarmList').addEventListener('click', async (e) => {
  const del = e.target.closest('[data-adel]'), re = e.target.closest('[data-react]');
  try {
    if (del) { e.stopPropagation(); return deleteAlarm(del.dataset.adel); }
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
    if (!a.active || a.symbol !== S.symbol || a.kind === 'pct') continue;
    alarmLines.push(candleSeries.createPriceLine({ price: a.price, color: T.accent, lineWidth: 1, lineStyle: LWC.LineStyle.Dashed, axisLabelVisible: true, title: '🔔' }));
  }
}
function announceAlarm(a) {
  const msg = a.kind === 'pct'
    ? `${shortSym(a.symbol)} a bougé de plus de ${a.pct} % (prix : ${fmt(a.triggered_price)})`
    : `${shortSym(a.symbol)} ${a.direction === 'above' ? 'a dépassé' : 'est passé sous'} ${fmt(a.price)} (prix : ${fmt(a.triggered_price)})`;
  toast('🔔 ' + esc(msg), 'alarm');
  beep();
  if ('Notification' in window && Notification.permission === 'granted') {
    navigator.serviceWorker?.getRegistration().then((reg) => reg ? reg.showNotification(tr('Alarme NidPie'), { body: tr(msg), icon: 'icons/icon-192.png', tag: a.id }) : new Notification(tr('Alarme NidPie'), { body: tr(msg) }))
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
  $('#portPanel').hidden = t !== 'port'; $('#notesPanel').hidden = t !== 'notes'; $('#agendaPanel').hidden = t !== 'agenda';
  if (t === 'port') { renderPortfolio(); loadPortHistory(); }
  if (t === 'agenda') loadAgenda();
}
function setView(v) {
  if (!$('#home').hidden) showHome(false);
  if (v === 'settings') { openSettings(); return; }
  document.body.classList.remove('view-watch', 'view-alarms', 'view-port', 'view-notes', 'view-agenda');
  if (v !== 'chart') { document.body.classList.add('view-' + v); showTab(v); }
  $$('#bottomNav button').forEach((b) => b.classList.toggle('active', b.dataset.view === v));
  if (v === 'chart') scheduleDraw();
  saveRoute();
}
$('#bottomNav').addEventListener('click', (e) => { const b = e.target.closest('[data-view]'); if (b) setView(b.dataset.view); });
// téléphone : glisser le doigt à gauche ou à droite pour passer d'un onglet à l'autre (pas sur le graphique ni sur ce qui défile de côté)
const SWIPE_VIEWS = ['chart', 'watch', 'alarms', 'port', 'agenda'];
let sw0 = null;
function scrollsSideways(el) {
  for (; el && el !== document.body; el = el.parentElement) {
    if (el.scrollWidth > el.clientWidth + 2 && /(auto|scroll)/.test(getComputedStyle(el).overflowX)) return true;
  }
  return false;
}
document.addEventListener('touchstart', (e) => {
  sw0 = null;
  if (!mobile() || e.touches.length !== 1 || !$('#home').hidden || document.querySelector('dialog[open], .ctx')) return;
  const tg = e.target;
  if (tg.closest('#chartWrap, input, textarea, select, #bottomNav, .w-handle') || scrollsSideways(tg)) return;
  const cur = $('#bottomNav button.active')?.dataset.view;
  if (!SWIPE_VIEWS.includes(cur)) return;
  const t = e.touches[0]; sw0 = { x: t.clientX, y: t.clientY, at: Date.now(), cur };
}, { passive: true });
document.addEventListener('touchend', (e) => {
  if (!sw0 || dragW) { sw0 = null; return; }
  const t = e.changedTouches[0], dx = t.clientX - sw0.x, dy = t.clientY - sw0.y;
  const ok = Math.abs(dx) > 70 && Math.abs(dx) > Math.abs(dy) * 1.8 && Date.now() - sw0.at < 700;
  if (ok) {
    const i = SWIPE_VIEWS.indexOf(sw0.cur) + (dx < 0 ? 1 : -1);
    if (i >= 0 && i < SWIPE_VIEWS.length) setView(SWIPE_VIEWS[i]);
  }
  sw0 = null;
}, { passive: true });

// ============================================================ réglages / Telegram
const settingsDlg = $('#settingsDlg');
function fmtDate(iso) {
  if (!iso) return '';
  const d = new Date(iso); if (isNaN(d)) return '';
  return d.toLocaleString(LOC, { dateStyle: 'long', timeStyle: 'short' });
}
async function checkVersion() {
  $('#verInst').textContent = S.version ? `n° ${S.version}` : '?';
  $('#verInstDate').textContent = S.buildDate ? `publiée le ${fmtDate(S.buildDate)}` : (S.version === 'dev' ? 'version de développement' : '');
  $('#verLatest').textContent = 'recherche…'; $('#verLatestDate').textContent = ''; $('#verState').textContent = '';
  try {
    const r = await fetch('https://api.github.com/repos/Cedwik/NidPie/releases/latest').then((x) => x.json());
    const n = (r.tag_name || '').replace('build-', '');
    $('#verLatest').textContent = n ? `n° ${n}` : '?';
    $('#verLatestDate').textContent = r.published_at ? `publiée le ${fmtDate(r.published_at)}` : '';
    const st = $('#verState');
    if (!n || !S.version || S.version === 'dev') st.textContent = '';
    else if (+S.version >= +n) { st.textContent = '✅ Vous avez la dernière version'; st.className = 'status ok'; }
    else { st.textContent = '⏳ Une nouvelle version est disponible : elle s\'installera automatiquement d\'ici quelques minutes (Watchtower). Rechargez ensuite la page.'; st.className = 'status ko'; }
  } catch { $('#verLatest').textContent = 'indisponible'; }
}
async function openSettings() {
  $('#srvUrl').textContent = location.origin;
  renderThemeUI();
  checkVersion();
  setTab(store.get('set_tab', 'account'));
  $('#privDefault').checked = !!S.privacy;
  $('#dispCur').value = DISP;
  $$('#favShowSeg button').forEach((b) => b.classList.toggle('active', b.dataset.fs === favShow()));
  settingsDlg.showModal();
  refreshTg(); renderAccount(); renderBackups(); renderUsage();
}
// onglets des réglages (le dernier ouvert est retenu)
function setTab(k) {
  if (!document.querySelector(`.set-pane[data-pane="${k}"]`)) k = 'account';
  $$('#setNav button').forEach((b) => { b.classList.toggle('active', b.dataset.st === k); b.setAttribute('aria-selected', b.dataset.st === k); });
  $$('.set-pane').forEach((p) => { p.hidden = p.dataset.pane !== k; });
  $('.set-body').scrollTop = 0;
  store.set('set_tab', k);
}
$('#setNav').addEventListener('click', (e) => {
  if (e.target.closest('[data-guide]')) { settingsDlg.close(); showHome(true); openDetail('guide'); return; }
  const b = e.target.closest('[data-st]'); if (b) setTab(b.dataset.st);
});
$('#dispCur').addEventListener('change', async (e) => {
  DISP = DISP_CURS[e.target.value] ? e.target.value : 'EUR';
  try { localStorage.setItem('vigie_disp_cur', JSON.stringify(DISP)); } catch {}
  await refreshQuotes();   // va chercher le taux de la nouvelle devise
  const loc = { localization: { locale: LOC, priceFormatter: (v) => (S.privacy ? '•••' : money(v, 0)) } };
  try { phChart?.applyOptions(loc); } catch {} try { hpChart?.applyOptions(loc); } catch {}
  renderPortfolio(); renderPortHistory?.(); S.platsFull = true; renderHome(); if (S.homePage === 'port') drawPortDetailChart?.();
  toast(t('Montants affichés en {0}', DISP));
});
$('#favShowSeg').addEventListener('click', (e) => {
  const b = e.target.closest('[data-fs]'); if (!b || !FAV_SHOW.includes(b.dataset.fs)) return;
  store.set('fav_show', b.dataset.fs);
  $$('#favShowSeg button').forEach((x) => x.classList.toggle('active', x === b));
  renderFavbar();
});
$('#privDefault').addEventListener('change', (e) => { if (!!S.privacy !== e.target.checked) $('#privBtn').click(); });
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
// vide le cache du site et le service worker, puis recharge
$('#hardReload').addEventListener('click', async () => {
  try {
    const regs = await navigator.serviceWorker?.getRegistrations?.() || [];
    await Promise.all(regs.map((r) => r.unregister()));
    const keys = await caches?.keys?.() || [];
    await Promise.all(keys.map((k) => caches.delete(k)));
  } catch {}
  location.reload();
});
$('#logoutBtn').addEventListener('click', async () => {
  try { await api('/account/logout', { method: 'POST' }); } catch {}
  store.set('code', ''); CODE = ''; settingsDlg.close(); showLogin();
});
$('#logoutAllBtn').addEventListener('click', async () => {
  if (!confirm(t('Déconnecter tous vos appareils ? Il faudra vous reconnecter partout, y compris ici.'))) return;
  try { await api('/account/logout-all', { method: 'POST' }); } catch {}
  store.set('code', ''); CODE = ''; settingsDlg.close(); showLogin();
});
// ---------- photo de profil : recadrée en carré et réduite à 256 × 256 dans le navigateur avant l'envoi
S.avatar = null;
async function loadAvatar() { try { S.avatar = (await api('/account/avatar')).data || null; } catch { S.avatar = null; } showAvatar(); }
function showAvatar() {
  const b = $('#settingsBtn');
  if (S.avatar) { b.innerHTML = `<img class="avatar-sm" src="${esc(S.avatar)}" alt="">`; b.classList.add('has-avatar'); }
  else { b.textContent = '⚙'; b.classList.remove('has-avatar'); }
}
function avatarHtml(name, big) {
  const cls = 'avatar' + (big ? ' big' : '');
  return S.avatar ? `<img class="${cls}" src="${esc(S.avatar)}" alt="">` : `<span class="${cls} initials">${esc((name || '?').slice(0, 1).toUpperCase())}</span>`;
}
async function pickAvatar(file) {
  if (!file || !file.type.startsWith('image/')) return toast(t('Choisissez une image.'));
  try {
    // lecture en « data URL » (les adresses blob: sont bloquées par la politique de sécurité du site)
    const url = await new Promise((ok, ko) => { const r = new FileReader(); r.onload = () => ok(r.result); r.onerror = ko; r.readAsDataURL(file); });
    const img = await new Promise((ok, ko) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => ko(new Error(t('Image illisible.'))); i.src = url; });
    const side = Math.min(img.naturalWidth, img.naturalHeight), N = 256;
    const c = document.createElement('canvas'); c.width = c.height = N;
    c.getContext('2d').drawImage(img, (img.naturalWidth - side) / 2, (img.naturalHeight - side) / 2, side, side, 0, 0, N, N);
    let data = c.toDataURL('image/webp', 0.86);
    if (!data.startsWith('data:image/webp')) data = c.toDataURL('image/jpeg', 0.86);
    await api('/account/avatar', { method: 'PUT', body: { data } });
    S.avatar = data; showAvatar(); renderAccount(); toast(t('Photo enregistrée ✓'));
  } catch (x) { toast('⚠ ' + esc(t(x.message || "Image illisible."))); }
}
// ---------- mon compte
async function renderAccount() {
  let a; try { a = await api('/account'); } catch { return; }
  S.account = a;
  const box = $('#accBox');
  const who = a.user ? t('Connecté en tant que {0}', a.user) : t('Propriétaire du serveur (code d\'accès)');
  box.innerHTML = `<div class="acc-head">${avatarHtml(a.user || 'P', true)}<div><p><b>${esc(who)}</b>${a.owner ? ` <span class="plat-tag">${esc(t('propriétaire'))}</span>` : ''}</p>
      <div class="row wrap"><label class="btn tiny" for="avatarFile">📷 ${esc(t(S.avatar ? 'Changer la photo' : 'Ajouter une photo'))}</label>${S.avatar ? `<button type="button" class="btn tiny ghost" id="avatarDel">${esc(t('Retirer'))}</button>` : ''}<input type="file" id="avatarFile" accept="image/*" hidden></div></div></div>
    ${a.owner && !a.user ? `<p class="small dim">${esc(t('Choisissez un identifiant et un mot de passe pour vous connecter sans le code, sur le site comme dans les applis.'))}</p>` : ''}
    <form id="accPwForm" class="acc-form">
      ${a.owner && !a.user ? `<input id="accUser" autocomplete="username" autocapitalize="none" maxlength="32" placeholder="${esc(t('Identifiant'))}">` : ''}
      ${a.has_password ? `<input id="accCur" type="password" autocomplete="current-password" maxlength="200" placeholder="${esc(t('Mot de passe actuel'))}">` : ''}
      <input id="accNew" type="password" autocomplete="new-password" maxlength="200" placeholder="${esc(t(a.has_password ? 'Nouveau mot de passe' : 'Mot de passe (8 caractères ou plus)'))}">
      <button class="btn" type="submit">${esc(t(a.owner && !a.user ? 'Créer mon identifiant' : 'Changer le mot de passe'))}</button>
    </form>
`;
  $('#accDeleteRow').hidden = a.owner;
  $('#adminBox').innerHTML = a.owner ? `<h3>${esc(t('Serveur (propriétaire)'))}</h3>
    <label class="chk"><input type="checkbox" id="accSignup" ${a.open_signup ? 'checked' : ''}> ${esc(t('Inscriptions ouvertes'))}</label>
    <p class="small dim">${esc(t('{0} comptes sur ce serveur', a.users))}. ${esc(t("Fermez les inscriptions si personne d'autre ne doit créer de compte."))}</p>
    <details class="bk-auto" id="usersBox"><summary>${esc(t('Gérer les comptes'))}</summary><div id="usersList" class="users-list"></div></details>` : '';
  if (a.owner) $('#usersBox').addEventListener('toggle', (e) => { if (e.target.open) renderUsers(); });
  $('#avatarFile').addEventListener('change', (e) => { const f = e.target.files[0]; e.target.value = ''; pickAvatar(f); });
  $('#avatarDel')?.addEventListener('click', async () => { try { await api('/account/avatar', { method: 'DELETE' }); S.avatar = null; showAvatar(); renderAccount(); } catch (x) { toast('⚠ ' + esc(x.message)); } });
  $('#accPwForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const body = { new: $('#accNew').value, current: $('#accCur')?.value || '', username: $('#accUser')?.value.trim() || undefined };
    try { await api('/account/password', { method: 'POST', body }); toast(t('Enregistré ✓')); renderAccount(); } catch (x) { toast('⚠ ' + esc(t(x.message))); }
  });
  $('#accSignup')?.addEventListener('change', async (e) => { try { await api('/account/settings', { method: 'PUT', body: { open_signup: e.target.checked } }); toast(t('Enregistré ✓')); } catch (x) { toast('⚠ ' + esc(x.message)); } });
  $('#accDelete').onclick = async () => {
    const pw = prompt(t('Pour supprimer définitivement votre compte et toutes ses données, entrez votre mot de passe :'));
    if (!pw) return;
    try { await api('/account', { method: 'DELETE', body: { password: pw } }); store.set('code', ''); CODE = ''; settingsDlg.close(); showLogin(); } catch (x) { toast('⚠ ' + esc(t(x.message))); }
  };
}
// ---------- gestion des comptes (propriétaire)
async function renderUsers() {
  let list = []; try { list = await api('/admin/users'); } catch (x) { $('#usersList').textContent = x.message; return; }
  const when = (ts) => (ts ? new Date(ts * 1000).toLocaleDateString(LOC, { day: 'numeric', month: 'short', year: 'numeric' }) : '—');
  $('#usersList').innerHTML = `<div class="ul-row ul-head small dim"><span>${esc(t('Identifiant'))}</span><span>${esc(t('Créé le'))}</span><span>${esc(t('Dernière activité'))}</span><span>${esc(t('Appareils'))}</span><span></span></div>` +
    list.map((u) => `<div class="ul-row"><span><b>${esc(u.username || t('(sans identifiant)'))}</b>${u.owner ? ` <span class="plat-tag">${esc(t('propriétaire'))}</span>` : ''}</span>
      <span class="small">${esc(when(u.created))}</span><span class="small">${esc(u.last_seen ? when(u.last_seen) : t('jamais'))}</span><span class="small">${u.sessions}</span>
      <span>${u.owner ? '' : `<button class="btn tiny danger" data-udel="${esc(u.id)}" data-uname="${esc(u.username)}">${esc(t('Supprimer'))}</button>`}</span></div>`).join('');
}
$('#adminBox').addEventListener('click', async (e) => {
  const b = e.target.closest('[data-udel]'); if (!b) return;
  if (!confirm(t('Supprimer définitivement le compte « {0} » et toutes ses données ? C\'est irréversible.', b.dataset.uname))) return;
  try { await api('/admin/users/' + encodeURIComponent(b.dataset.udel), { method: 'DELETE' }); toast(t('Compte supprimé')); renderUsers(); renderAccount(); } catch (x) { toast('⚠ ' + esc(x.message)); }
});
// ---------- sauvegardes
$('#bkDownload').addEventListener('click', async () => {
  try {
    const r = await fetch('api/backup', { headers: { 'X-Vigie-Code': CODE } });
    if (!r.ok) throw new Error('Erreur ' + r.status);
    const blob = await r.blob(), a = document.createElement('a');
    a.href = URL.createObjectURL(blob); a.download = `nidpie-sauvegarde-${todayKey()}.json`; document.body.appendChild(a); a.click(); a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  } catch (x) { toast('⚠ ' + esc(x.message)); }
});
$('#bkFile').addEventListener('change', async (e) => {
  const f = e.target.files[0]; e.target.value = ''; if (!f) return;
  if (!confirm(t('Remplacer toutes les données de votre compte par celles de « {0} » ? L\'état actuel est gardé dans les sauvegardes automatiques.', f.name))) return;
  try { const txt = await f.text(); JSON.parse(txt); await api('/restore', { method: 'POST', body: txt }); toast(t('Sauvegarde restaurée ✓')); setTimeout(() => location.reload(), 900); }
  catch (x) { toast('⚠ ' + esc(t(x instanceof SyntaxError ? 'ce fichier n\'est pas une sauvegarde NidPie valide' : x.message))); }
});
// place occupée par les données du compte (limite fixée par le serveur)
const fmtBytes = (b) => (b >= 1048576 ? fmt(b / 1048576, b % 1048576 ? 1 : 0) + ' ' + t('Mo') : fmt(Math.max(1, Math.round(b / 1024)), 0) + ' ' + t('Ko'));
async function renderUsage() {
  const box = $('#usageBox');
  let u; try { u = await api('/usage'); } catch { box.textContent = t('indisponible'); return; }
  if (!(u.bytes >= 0 && u.max > 0)) { box.textContent = t('indisponible'); return; }
  const pct = Math.min(100, u.bytes / u.max * 100);
  const NAMES = { positions: 'Portefeuille', history: 'Historique du portefeuille', virtuals: 'Portefeuilles virtuels', notes: 'Notes', drawings: 'Dessins', alarms: 'Alarmes', watchlist: 'Liste de suivi' };
  const parts = Object.entries(u.parts || {}).filter(([k, v]) => NAMES[k] && v > 2).sort((a, b) => b[1] - a[1]);
  box.className = 'usage-box small';
  box.innerHTML = `<div class="usage-line"><b>${esc(t('{0} sur {1}', fmtBytes(u.bytes), fmtBytes(u.max)))}</b><span class="dim">${pct < 0.1 ? '&lt; ' + esc(fmt(0.1, 1)) : esc(fmt(pct, pct < 10 ? 1 : 0))} %</span></div>
    <div class="usage-bar ${pct > 85 ? 'full' : ''}" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round(pct)}"><i style="width:${Math.max(pct, 0.5).toFixed(1)}%"></i></div>
    <div class="usage-parts dim">${parts.map(([k, v]) => `<span>${esc(t(NAMES[k]))} · ${esc(fmtBytes(v))}</span>`).join('')}</div>
    ${pct > 85 ? `<p class="down">${esc(t('Espace presque plein : supprimez d\'anciennes notes ou des dessins inutiles.'))}</p>` : ''}`;
}
async function renderBackups() {
  let list = []; try { list = await api('/backups'); } catch {}
  const label = (n) => { const m = n.match(/^(avant-restauration-)?(\d{4})-(\d{2})-(\d{2})(?:-(\d{2})(\d{2}))?/); if (!m) return n; const d = new Date(+m[2], +m[3] - 1, +m[4], +(m[5] || 0), +(m[6] || 0)); return (m[1] ? t('Avant restauration') + ' · ' : '') + d.toLocaleDateString(LOC, { weekday: 'short', day: 'numeric', month: 'long', year: 'numeric' }) + (m[5] ? ' ' + m[5] + ':' + m[6] : ''); };
  $('#bkList').innerHTML = list.length ? list.map((b) => `<li><span>${esc(label(b.name))}</span><button class="btn tiny" data-bk="${esc(b.name)}">${esc(t('Restaurer'))}</button></li>`).join('') : `<li class="dim small">${esc(t('Aucune pour l\'instant : la première est faite dans les heures qui suivent.'))}</li>`;
}
$('#bkList').addEventListener('click', async (e) => {
  const b = e.target.closest('[data-bk]'); if (!b) return;
  if (!confirm(t('Revenir à cette sauvegarde ? L\'état actuel est gardé juste avant, au cas où.'))) return;
  try { await api(`/backups/${encodeURIComponent(b.dataset.bk)}/restore`, { method: 'POST' }); toast(t('Sauvegarde restaurée ✓')); setTimeout(() => location.reload(), 900); } catch (x) { toast('⚠ ' + esc(x.message)); }
});
settingsDlg.addEventListener('close', () => { if (mobile()) setView('chart'); });

// fermeture des dialogues
$$('[data-close]').forEach((b) => b.addEventListener('click', () => b.closest('dialog').close()));
// Fenêtres avec formulaire : un clic à côté ou Échap demande confirmation si un champ a été modifié.
// « Annuler » ferme toujours sans question (choix explicite).
function formSnap(d) {
  return [...d.querySelectorAll('input, select, textarea')].map((e) => (e.type === 'checkbox' ? e.checked : e.value)).join('\u0001') + (d.id === 'alarmDlg' ? '|' + alarmKind : '');
}
['posDlg', 'alarmDlg'].forEach((id) => {
  const d = $('#' + id), open = d.showModal.bind(d);
  d.showModal = () => { open(); d._snap = formSnap(d); };
  d.addEventListener('close', () => { d._snap = null; });
});
function tryClose(d) {
  if (d._snap != null && formSnap(d) !== d._snap && !confirm(t('Abandonner les modifications ?'))) return;
  d.close();
}
$$('dialog').forEach((d) => {
  let downOnBackdrop = false;
  // la fenêtre ne se ferme que si le clic commence ET finit à côté (pas en sélectionnant du texte)
  d.addEventListener('pointerdown', (e) => { downOnBackdrop = e.target === d; });
  d.addEventListener('click', (e) => { if (e.target === d && downOnBackdrop) tryClose(d); downOnBackdrop = false; });
  d.addEventListener('cancel', (e) => { if (d._snap != null && formSnap(d) !== d._snap) { e.preventDefault(); tryClose(d); } });
});

// ============================================================ indicateurs
const IND_DEFAULT = {
  ma1: { on: false, type: 'SMA', p: 20, color: '#f0b429' },
  ma2: { on: false, type: 'EMA', p: 50, color: '#4c9cff' },
  ma3: { on: false, type: 'SMA', p: 200, color: '#b07cff' },
  bb: { on: false, p: 20, k: 2 },
  rsi: { on: false, p: 14 },
  macd: { on: false, f: 12, s: 26, sig: 9 },
  vol: { on: true },
  // superposés
  vwap: { on: false },
  kc: { on: false, p: 20, k: 2 },
  dc: { on: false, p: 20 },
  ichi: { on: false, t: 9, k: 26, b: 52 },
  psar: { on: false, step: 0.02, max: 0.2 },
  st: { on: false, p: 10, k: 3 },
  // panneaux séparés
  stoch: { on: false, p: 14, s: 3 },
  atr: { on: false, p: 14 },
  adx: { on: false, p: 14 },
  cci: { on: false, p: 20 },
  wr: { on: false, p: 14 },
  mfi: { on: false, p: 14 },
  obv: { on: false },
};
let IND = Object.assign(JSON.parse(JSON.stringify(IND_DEFAULT)), store.get('ind', {}));
let indSeries = [];

function smaArr(v, p) { const o = new Array(v.length).fill(NaN); let s = 0; for (let i = 0; i < v.length; i++) { s += v[i]; if (i >= p) s -= v[i - p]; if (i >= p - 1) o[i] = s / p; } return o; }
function emaArr(v, p) { const o = new Array(v.length).fill(NaN); const k = 2 / (p + 1); let e; for (let i = 0; i < v.length; i++) { if (isNaN(v[i])) continue; e = e === undefined ? v[i] : v[i] * k + e * (1 - k); if (i >= p - 1) o[i] = e; } return o; }
function rsiArr(c, p) {
  const o = new Array(c.length).fill(NaN); let g = 0, l = 0;
  for (let i = 1; i < c.length; i++) {
    const d = c[i] - c[i - 1], up = Math.max(d, 0), dn = Math.max(-d, 0);
    if (i <= p) { g += up; l += dn; if (i === p) { g /= p; l /= p; o[i] = 100 - 100 / (1 + g / (l || 1e-12)); } }
    else { g = (g * (p - 1) + up) / p; l = (l * (p - 1) + dn) / p; o[i] = 100 - 100 / (1 + g / (l || 1e-12)); }
  }
  return o;
}
function toLine(vals) { const out = []; vals.forEach((v, i) => { if (!isNaN(v)) out.push({ time: S.bars[i].time, value: v }); }); return out; }

function clearIndicators() {
  indSeries.forEach((x) => { try { chart.removeSeries(x.s); } catch {} }); indSeries = [];
  for (let i = chart.panes().length - 1; i > 0; i--) { try { chart.removePane(i); } catch {} }
}
const closes = () => S.bars.map((b) => b.close);
function bbBands() {
  const c = closes(), p = IND.bb.p, mid = smaArr(c, p), up = [], lo = [];
  for (let i = 0; i < c.length; i++) {
    if (isNaN(mid[i])) { up.push(NaN); lo.push(NaN); continue; }
    let s2 = 0; for (let j = i - p + 1; j <= i; j++) s2 += (c[j] - mid[i]) ** 2;
    const sd = Math.sqrt(s2 / p); up.push(mid[i] + IND.bb.k * sd); lo.push(mid[i] - IND.bb.k * sd);
  }
  return { mid, up, lo };
}
function macdCalc() {
  const c = closes(), ef = emaArr(c, IND.macd.f), es = emaArr(c, IND.macd.s);
  const macd = c.map((_, i) => ef[i] - es[i]);
  const first = macd.findIndex((v) => !isNaN(v));
  const sig = new Array(c.length).fill(NaN);
  if (first >= 0) emaArr(macd.slice(first), IND.macd.sig).forEach((v, i) => (sig[first + i] = v));
  return { macd, sig };
}
// ---------- autres indicateurs (calculés sur les bougies chargées)
const highs = () => S.bars.map((b) => b.high), lows = () => S.bars.map((b) => b.low), vols = () => S.bars.map((b) => b.volume || 0);
function rollMax(v, p) { return v.map((_, i) => (i < p - 1 ? NaN : Math.max(...v.slice(i - p + 1, i + 1)))); }
function rollMin(v, p) { return v.map((_, i) => (i < p - 1 ? NaN : Math.min(...v.slice(i - p + 1, i + 1)))); }
function trArr() { const b = S.bars; return b.map((x, i) => (i ? Math.max(x.high - x.low, Math.abs(x.high - b[i - 1].close), Math.abs(x.low - b[i - 1].close)) : x.high - x.low)); }
function wilder(v, p) {   // moyenne lissée de Wilder (ATR, ADX)
  const o = new Array(v.length).fill(NaN); let s = 0;
  for (let i = 0; i < v.length; i++) { if (i < p) { s += v[i]; if (i === p - 1) o[i] = s / p; } else o[i] = (o[i - 1] * (p - 1) + v[i]) / p; }
  return o;
}
const atrArr = (p) => wilder(trArr(), p);
function vwapArr() {   // remis à zéro chaque jour en intrajournalier, cumulé sur tout l'historique sinon
  const b = S.bars, step = b.length > 1 ? b[1].time - b[0].time : 86400, daily = step < 86400;
  let pv = 0, vv = 0, day = null;
  return b.map((x) => { const d = Math.floor(x.time / 86400); if (daily && d !== day) { pv = 0; vv = 0; day = d; } const v = x.volume || 0; pv += ((x.high + x.low + x.close) / 3) * v; vv += v; return vv ? pv / vv : NaN; });
}
function kcBands() { const mid = emaArr(closes(), IND.kc.p), a = atrArr(10); return { mid, up: mid.map((m, i) => m + IND.kc.k * a[i]), lo: mid.map((m, i) => m - IND.kc.k * a[i]) }; }
function dcBands() { const up = rollMax(highs(), IND.dc.p), lo = rollMin(lows(), IND.dc.p); return { up, lo, mid: up.map((u, i) => (u + lo[i]) / 2) }; }
function futureTimes(n) { const b = S.bars, st = b.length > 1 ? b[b.length - 1].time - b[b.length - 2].time : 86400; return Array.from({ length: n }, (_, i) => b[b.length - 1].time + st * (i + 1)); }
function ichiCalc() {
  const h = highs(), l = lows(), mid = (p) => rollMax(h, p).map((x, i) => (x + rollMin(l, p)[i]) / 2);
  const ten = mid(IND.ichi.t), kij = mid(IND.ichi.k), sb = mid(IND.ichi.b), sh = IND.ichi.k;
  const times = [...S.bars.map((b) => b.time), ...futureTimes(sh)];
  const shift = (v) => { const o = []; v.forEach((x, i) => { if (!isNaN(x) && times[i + sh] !== undefined) o.push({ time: times[i + sh], value: x }); }); return o; };
  return { ten: toLine(ten), kij: toLine(kij), a: shift(ten.map((x, i) => (x + kij[i]) / 2)), b: shift(sb) };
}
function psarArr() {
  const b = S.bars, o = new Array(b.length).fill(NaN); if (b.length < 3) return o;
  let up = b[1].close >= b[0].close, af = IND.psar.step, ep = up ? b[0].high : b[0].low, sar = up ? b[0].low : b[0].high;
  for (let i = 1; i < b.length; i++) {
    sar = sar + af * (ep - sar);
    if (up) { sar = Math.min(sar, b[i - 1].low, b[Math.max(0, i - 2)].low); if (b[i].low < sar) { up = false; sar = ep; ep = b[i].low; af = IND.psar.step; } else if (b[i].high > ep) { ep = b[i].high; af = Math.min(af + IND.psar.step, IND.psar.max); } }
    else { sar = Math.max(sar, b[i - 1].high, b[Math.max(0, i - 2)].high); if (b[i].high > sar) { up = true; sar = ep; ep = b[i].high; af = IND.psar.step; } else if (b[i].low < ep) { ep = b[i].low; af = Math.min(af + IND.psar.step, IND.psar.max); } }
    o[i] = sar;
  }
  return o;
}
function supertrend() {   // ligne verte sous le cours en tendance haussière, rouge au-dessus en baissière
  const b = S.bars, a = atrArr(IND.st.p), out = []; let fu = NaN, fl = NaN, dir = 1;
  for (let i = 0; i < b.length; i++) {
    if (isNaN(a[i])) continue;
    const m = (b[i].high + b[i].low) / 2, bu = m + IND.st.k * a[i], bl = m - IND.st.k * a[i], pc = i ? b[i - 1].close : b[i].close;
    fu = isNaN(fu) || bu < fu || pc > fu ? bu : fu; fl = isNaN(fl) || bl > fl || pc < fl ? bl : fl;
    if (dir === 1 && b[i].close < fl) dir = -1; else if (dir === -1 && b[i].close > fu) dir = 1;
    out.push({ time: b[i].time, value: dir === 1 ? fl : fu, color: dir === 1 ? T.up : T.down });
  }
  return out;
}
function stochCalc() {
  const c = closes(), hh = rollMax(highs(), IND.stoch.p), ll = rollMin(lows(), IND.stoch.p);
  const raw = c.map((x, i) => (hh[i] - ll[i] ? (100 * (x - ll[i])) / (hh[i] - ll[i]) : 50));
  const k = smaArr(raw.map((x) => (isNaN(x) ? 0 : x)), IND.stoch.s).map((x, i) => (i < IND.stoch.p + IND.stoch.s - 2 ? NaN : x));
  const d = smaArr(k.map((x) => (isNaN(x) ? 0 : x)), 3).map((x, i) => (isNaN(k[i]) || i < IND.stoch.p + IND.stoch.s ? NaN : x));
  return { k, d };
}
function adxCalc() {
  const b = S.bars, p = IND.adx.p, pdm = [0], mdm = [0];
  for (let i = 1; i < b.length; i++) { const u = b[i].high - b[i - 1].high, d = b[i - 1].low - b[i].low; pdm.push(u > d && u > 0 ? u : 0); mdm.push(d > u && d > 0 ? d : 0); }
  const tr = wilder(trArr(), p), sp = wilder(pdm, p), sm = wilder(mdm, p);
  const pdi = sp.map((x, i) => (100 * x) / tr[i]), mdi = sm.map((x, i) => (100 * x) / tr[i]);
  const dx = pdi.map((x, i) => (x + mdi[i] ? (100 * Math.abs(x - mdi[i])) / (x + mdi[i]) : NaN));
  const first = dx.findIndex((x) => !isNaN(x)), adx = new Array(dx.length).fill(NaN);
  if (first >= 0) wilder(dx.slice(first), p).forEach((x, i) => (adx[first + i] = x));
  return { pdi, mdi, adx };
}
function cciArr() {
  const p = IND.cci.p, tp = S.bars.map((b) => (b.high + b.low + b.close) / 3), m = smaArr(tp, p);
  return tp.map((x, i) => { if (isNaN(m[i])) return NaN; let md = 0; for (let j = i - p + 1; j <= i; j++) md += Math.abs(tp[j] - m[i]); md /= p; return md ? (x - m[i]) / (0.015 * md) : 0; });
}
function wrArr() { const c = closes(), hh = rollMax(highs(), IND.wr.p), ll = rollMin(lows(), IND.wr.p); return c.map((x, i) => (hh[i] - ll[i] ? (-100 * (hh[i] - x)) / (hh[i] - ll[i]) : NaN)); }
function mfiArr() {
  const b = S.bars, p = IND.mfi.p, tp = b.map((x) => (x.high + x.low + x.close) / 3), o = new Array(b.length).fill(NaN);
  for (let i = p; i < b.length; i++) { let pos = 0, neg = 0; for (let j = i - p + 1; j <= i; j++) { const f = tp[j] * (b[j].volume || 0); if (tp[j] > tp[j - 1]) pos += f; else if (tp[j] < tp[j - 1]) neg += f; } o[i] = neg ? 100 - 100 / (1 + pos / neg) : 100; }
  return o;
}
function obvArr() { const b = S.bars; let s = 0; return b.map((x, i) => { if (i) s += x.close > b[i - 1].close ? x.volume || 0 : x.close < b[i - 1].close ? -(x.volume || 0) : 0; return s; }); }

// crée les séries (une seule fois) ; les données sont recalculées par refreshIndicators()
function buildIndicators() {
  if (!chart || !S.bars.length) return;
  clearIndicators();
  const pf = { type: 'price', precision: S.prec, minMove: 1 / 10 ** S.prec };
  const add = (type, opts, pane, calc) => {
    const s = chart.addSeries(type, { priceLineVisible: false, lastValueVisible: false, crosshairMarkerVisible: false, priceFormat: pf, ...opts }, pane);
    indSeries.push({ s, calc }); return s;
  };
  const line = (calc, color, pane = 0, w = 1.5, style = 0, extra = {}) => add(LWC.LineSeries, { color, lineWidth: w, lineStyle: style, ...extra }, pane, calc);
  for (const k of ['ma1', 'ma2', 'ma3']) {
    const m = IND[k];
    if (m.on) line(() => toLine(m.type === 'EMA' ? emaArr(closes(), m.p) : smaArr(closes(), m.p)), m.color);
  }
  if (IND.bb.on) {
    line(() => toLine(bbBands().mid), 'rgba(46,196,214,.8)', 0, 1, 2);
    line(() => toLine(bbBands().up), '#2ec4d6', 0, 1);
    line(() => toLine(bbBands().lo), '#2ec4d6', 0, 1);
  }
  if (IND.vwap.on) line(() => toLine(vwapArr()), '#ff6fb5', 0, 1.5);
  if (IND.kc.on) { line(() => toLine(kcBands().mid), 'rgba(255,159,67,.75)', 0, 1, 2); line(() => toLine(kcBands().up), '#ff9f43', 0, 1); line(() => toLine(kcBands().lo), '#ff9f43', 0, 1); }
  if (IND.dc.on) { line(() => toLine(dcBands().mid), 'rgba(122,214,122,.7)', 0, 1, 2); line(() => toLine(dcBands().up), '#7ad67a', 0, 1); line(() => toLine(dcBands().lo), '#7ad67a', 0, 1); }
  if (IND.ichi.on) {
    line(() => ichiCalc().ten, '#4c9cff', 0, 1); line(() => ichiCalc().kij, '#e5484d', 0, 1);
    line(() => ichiCalc().a, 'rgba(46,204,113,.85)', 0, 1); line(() => ichiCalc().b, 'rgba(229,72,77,.85)', 0, 1);
  }
  if (IND.psar.on) line(() => toLine(psarArr()), '#f0b429', 0, 1, 0, { lineVisible: false, pointMarkersVisible: true, pointMarkersRadius: 1.6 });
  if (IND.st.on) line(() => supertrend(), T.up, 0, 2);
  let pane = 1;
  if (IND.rsi.on) {
    const s = line(() => toLine(rsiArr(closes(), IND.rsi.p)), '#b07cff', pane, 1.5, 0, { lastValueVisible: true, title: 'RSI ' + IND.rsi.p, priceFormat: { type: 'price', precision: 1, minMove: 0.1 } });
    [70, 30].forEach((v) => s.createPriceLine({ price: v, color: T.faint, lineWidth: 1, lineStyle: 2, axisLabelVisible: false }));
    pane++;
  }
  if (IND.macd.on) {
    add(LWC.HistogramSeries, {}, pane, () => { const { macd, sig } = macdCalc(); return macd.map((v, i) => (!isNaN(v) && !isNaN(sig[i]) ? { time: S.bars[i].time, value: v - sig[i], color: alpha(v - sig[i] >= 0 ? T.up : T.down, 0.6) } : null)).filter(Boolean); });
    line(() => toLine(macdCalc().macd), '#4c9cff', pane);
    line(() => toLine(macdCalc().sig), '#ff9f43', pane);
    pane++;
  }
  const osc = (title, calc, color, levels = [], prec = 1, more = []) => {
    const s = line(calc, color, pane, 1.5, 0, { lastValueVisible: true, title, priceFormat: { type: 'price', precision: prec, minMove: 1 / 10 ** prec } });
    levels.forEach((v) => s.createPriceLine({ price: v, color: T.faint, lineWidth: 1, lineStyle: 2, axisLabelVisible: false }));
    more.forEach(([c, col]) => line(c, col, pane, 1.2));
    pane++;
  };
  if (IND.stoch.on) osc('Stoch ' + IND.stoch.p, () => toLine(stochCalc().k), '#4c9cff', [80, 20], 1, [[() => toLine(stochCalc().d), '#ff9f43']]);
  if (IND.atr.on) osc('ATR ' + IND.atr.p, () => toLine(atrArr(IND.atr.p)), '#ff6fb5', [], S.prec);
  if (IND.adx.on) osc('ADX ' + IND.adx.p, () => toLine(adxCalc().adx), '#f0b429', [25], 1, [[() => toLine(adxCalc().pdi), T.up], [() => toLine(adxCalc().mdi), T.down]]);
  if (IND.cci.on) osc('CCI ' + IND.cci.p, () => toLine(cciArr()), '#2ec4d6', [100, -100], 0);
  if (IND.wr.on) osc('%R ' + IND.wr.p, () => toLine(wrArr()), '#b07cff', [-20, -80], 1);
  if (IND.mfi.on) osc('MFI ' + IND.mfi.p, () => toLine(mfiArr()), '#7ad67a', [80, 20], 1);
  if (IND.obv.on) osc('OBV', () => toLine(obvArr()), '#8fa3bf', [], 0);
  refreshIndicators();
  chart.panes().forEach((p, i) => p.setStretchFactor(i === 0 ? 4 : 1));
  volSeries.applyOptions({ visible: IND.vol.on });
  updateLegend({}); scheduleDraw();
}
function refreshIndicators() { indSeries.forEach((x) => x.s.setData(x.calc())); }
function indLegend() {
  const parts = [];
  for (const k of ['ma1', 'ma2', 'ma3']) if (IND[k].on) parts.push(`<span style="color:${IND[k].color}">${IND[k].type} ${IND[k].p}</span>`);
  if (IND.bb.on) parts.push(`<span style="color:#2ec4d6">BB ${IND.bb.p},${IND.bb.k}</span>`);
  if (IND.rsi.on) parts.push(`<span style="color:#b07cff">RSI ${IND.rsi.p}</span>`);
  if (IND.macd.on) parts.push(`<span style="color:#4c9cff">MACD</span>`);
  const extra = [['vwap', '#ff6fb5', 'VWAP'], ['kc', '#ff9f43', `KC ${IND.kc.p},${IND.kc.k}`], ['dc', '#7ad67a', `DC ${IND.dc.p}`], ['ichi', '#4c9cff', 'Ichimoku'], ['psar', '#f0b429', 'SAR'], ['st', T.up, `Supertrend ${IND.st.p},${IND.st.k}`],
    ['stoch', '#4c9cff', `Stoch ${IND.stoch.p}`], ['atr', '#ff6fb5', `ATR ${IND.atr.p}`], ['adx', '#f0b429', `ADX ${IND.adx.p}`], ['cci', '#2ec4d6', `CCI ${IND.cci.p}`], ['wr', '#b07cff', `%R ${IND.wr.p}`], ['mfi', '#7ad67a', `MFI ${IND.mfi.p}`], ['obv', '#8fa3bf', 'OBV']];
  for (const [k, c, l] of extra) if (IND[k]?.on) parts.push(`<span style="color:${c}">${l}</span>`);
  return parts.length ? `<div class="ind-leg">${parts.join(' · ')}</div>` : '';
}
function renderIndDialog() {
  const ma = (k) => `<div class="ind-row"><label class="sw"><input type="checkbox" data-k="${k}.on" ${IND[k].on ? 'checked' : ''}><span></span></label>
    <select data-k="${k}.type"><option ${IND[k].type === 'SMA' ? 'selected' : ''}>SMA</option><option ${IND[k].type === 'EMA' ? 'selected' : ''}>EMA</option></select>
    <span>Moyenne mobile</span><input type="number" min="2" max="500" data-k="${k}.p" value="${IND[k].p}"><input type="color" data-k="${k}.color" value="${IND[k].color}"></div>`;
  const num = (k, min, max, step = 1) => { const [a, b] = k.split('.'); return `<input type="number" min="${min}" max="${max}" step="${step}" data-k="${k}" value="${IND[a][b]}">`; };
  const row = (k, label, extra = '') => `<div class="ind-row"><label class="sw"><input type="checkbox" data-k="${k}.on" ${IND[k].on ? 'checked' : ''}><span></span></label><span class="grow">${label}</span>${extra}</div>`;
  $('#indBody').innerHTML = `<p class="dim small" style="margin-top:0">Superposés au graphique</p>${ma('ma1')}${ma('ma2')}${ma('ma3')}
    ${row('bb', 'Bandes de Bollinger', `<input type="number" min="2" max="200" data-k="bb.p" value="${IND.bb.p}"><input type="number" min="0.5" max="5" step="0.5" data-k="bb.k" value="${IND.bb.k}">`)}
    ${row('vol', 'Volume')}
    ${row('vwap', 'VWAP (prix moyen pondéré par le volume)')}
    ${row('kc', 'Canaux de Keltner', num('kc.p', 2, 200) + num('kc.k', 0.5, 5, 0.5))}
    ${row('dc', 'Canaux de Donchian', num('dc.p', 2, 200))}
    ${row('ichi', 'Ichimoku', num('ichi.t', 2, 100) + num('ichi.k', 2, 100) + num('ichi.b', 2, 200))}
    ${row('psar', 'SAR parabolique', num('psar.step', 0.01, 0.2, 0.01) + num('psar.max', 0.05, 1, 0.05))}
    ${row('st', 'Supertrend', num('st.p', 2, 100) + num('st.k', 0.5, 10, 0.5))}
    <p class="dim small">Dans un panneau séparé</p>
    ${row('rsi', 'RSI', `<input type="number" min="2" max="100" data-k="rsi.p" value="${IND.rsi.p}">`)}
    ${row('macd', 'MACD', `<input type="number" min="2" data-k="macd.f" value="${IND.macd.f}"><input type="number" min="2" data-k="macd.s" value="${IND.macd.s}"><input type="number" min="2" data-k="macd.sig" value="${IND.macd.sig}">`)}
    ${row('stoch', 'Stochastique', num('stoch.p', 2, 100) + num('stoch.s', 1, 20))}
    ${row('adx', 'ADX (force de la tendance, +DI / −DI)', num('adx.p', 2, 100))}
    ${row('atr', 'ATR (volatilité)', num('atr.p', 2, 100))}
    ${row('cci', 'CCI', num('cci.p', 2, 200))}
    ${row('wr', 'Williams %R', num('wr.p', 2, 100))}
    ${row('mfi', 'MFI (flux monétaire)', num('mfi.p', 2, 100))}
    ${row('obv', 'OBV (volume cumulé)')}
    <div class="row end"><button class="btn ghost" id="indReset">Réinitialiser</button></div>`;
  $('#indReset').onclick = () => { IND = JSON.parse(JSON.stringify(IND_DEFAULT)); store.set('ind', IND); renderIndDialog(); buildIndicators(); };
}
$('#indBody').addEventListener('change', (e) => {
  const k = e.target.dataset.k; if (!k) return;
  const [a, b] = k.split('.');
  IND[a][b] = e.target.type === 'checkbox' ? e.target.checked : e.target.type === 'number' ? Math.min(+e.target.max || Infinity, Math.max(+e.target.min || 0, +e.target.value || 0)) : e.target.value;
  store.set('ind', IND); buildIndicators();
});
$('#indBtn').addEventListener('click', () => { renderIndDialog(); $('#indDlg').showModal(); });

// ============================================================ notes par symbole
let noteSym = null;
// liens cliquables dans les notes : seulement http(s) (jamais javascript: ni autre), ouverts dans un nouvel onglet
const URL_RE = /\b(https?:\/\/[^\s<>"']+|www\.[^\s<>"']+\.[^\s<>"']+)/gi;
function trimUrl(u) { return u.replace(/[.,;:!?)\]}»]+$/, ''); }
function linkify(text) {
  let out = '', last = 0;
  for (const m of String(text).matchAll(URL_RE)) {
    const raw = trimUrl(m[0]); const href = /^www\./i.test(raw) ? 'https://' + raw : raw;
    let ok = false; try { ok = /^https?:$/.test(new URL(href).protocol); } catch {}
    out += esc(text.slice(last, m.index));
    out += ok ? `<a class="nlink" href="${esc(href)}" target="_blank" rel="noopener noreferrer">${esc(raw.replace(/^https?:\/\//, '').replace(/\/$/, ''))}</a>` : esc(raw);
    last = m.index + raw.length;
  }
  return out + esc(String(text).slice(last));
}
function noteLinks(text) {
  const seen = new Set(), out = [];
  for (const m of String(text).matchAll(URL_RE)) { const raw = trimUrl(m[0]); if (!seen.has(raw)) { seen.add(raw); out.push(raw); } }
  return out;
}
function renderNoteLinks() {
  const links = noteLinks($('#notesText').value);
  $('#notesLinks').innerHTML = links.length ? `<span class="small dim">${esc(t('Liens'))}</span>` + links.map((l) => linkify(l)).join('') : '';
}
async function loadNote() {
  noteSym = S.symbol;
  $('#notesSym').innerHTML = `${logoHtml(S.symbol, 'sm')} <b>${esc(shortSym(S.symbol))}</b>`;
  $('#notesStatus').textContent = '';
  try { const r = await api('/notes?symbol=' + encodeURIComponent(S.symbol)); if (noteSym === S.symbol) { $('#notesText').value = r.text || ''; markNote(); renderNoteLinks(); } } catch {}
}
function markNote() { $('#notesBtn').classList.toggle('has-note', !!$('#notesText').value.trim()); }
const saveNote = debounce(async () => {
  const sym = noteSym, text = $('#notesText').value;
  try { await api('/notes?symbol=' + encodeURIComponent(sym), { method: 'PUT', body: { text } }); $('#notesStatus').textContent = 'Enregistré ✓'; } catch { $('#notesStatus').textContent = '⚠ non enregistré'; }
}, 700);
$('#notesText').addEventListener('input', () => { $('#notesStatus').textContent = '…'; markNote(); renderNoteLinks(); saveNote(); });
$('#notesBtn').addEventListener('click', () => { if (mobile()) setView('notes'); else showTab('notes'); setTimeout(() => $('#notesText').focus(), 50); });

// ============================================================ portefeuille
S.positions = [];
async function loadPortfolio() { try { S.positions = await api('/portfolio'); } catch { S.positions = []; } renderPortfolio(); loadPlats(); }
// ---------- plateformes : mémo personnel (marche à suivre) et rappel de vérification, gardés sur le serveur
S.plats = {};
async function loadPlats() { try { S.plats = (await api('/platforms')) || {}; } catch {} }
const savePlats = debounce(async () => { try { await api('/platforms', { method: 'PUT', body: S.plats }); const st = document.getElementById('platSaved'); if (st) st.textContent = t('Enregistré ✓'); } catch (e) { toast('⚠ ' + esc(e.message)); } }, 700);
const todayKey = () => { const d = new Date(); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };
function platDue(info) {
  if (!info?.every_days) return false;
  if (!info.last_check) return true;
  return (Date.now() - Date.parse(info.last_check + 'T00:00:00')) / 864e5 >= info.every_days;
}
// toutes les plateformes connues (positions + historiques d'achats + mémos), triées par valeur
function platSummary() {
  const m = {};
  const get = (k) => (m[k] = m[k] || { name: k, value: 0, pos: [] });
  for (const p of S.positions) {
    const k = (p.platform || '').trim(); if (!k) continue;
    const g = get(k); g.pos.push(p);
    const q = S.quotes[p.symbol]; const v = q ? toEur(p.qty * q.price, q.currency) : null; if (v) g.value += v;
  }
  Object.keys(S.plats || {}).forEach(get);
  return Object.values(m).map((g) => ({ ...g, info: S.plats[g.name] || {}, due: platDue(S.plats[g.name]) })).sort((a, b) => b.due - a.due || b.value - a.value || a.name.localeCompare(b.name));
}
async function refreshWallets(manual) {
  try {
    if (manual) toast(t('Lecture des adresses…'));
    const r = await api('/wallets/refresh', { method: 'POST' });
    S.positions = await api('/portfolio'); renderPortfolio(); renderHome();
    if (manual) toast(r.changed ? t('{0} position(s) mise(s) à jour', r.changed) : t('Aucun changement sur vos adresses'));
  } catch (x) { if (manual) toast('⚠ ' + esc(x.message)); }
}
function savePortfolio() {
  api('/portfolio', { method: 'PUT', body: S.positions }).catch((e) => toast('⚠ ' + esc(e.message)));
  renderPortfolio(); phSimCache = null;
  loadPortHistory().then(() => { if (!$('#home').hidden) { renderHome(); drawPortDetailChart(); } });
}
function toEur(v, cur) {
  if (v == null) return null;
  if (cur === 'EUR') return v;
  if (cur === 'GBp') { const r = fxRate('GBP'); return r ? v / 100 / r : null; }   // actions de Londres cotées en pence
  const r = fxRate(cur);
  return r ? v / r : null;
}
function renderPortfolio() {
  const ul = $('#portList'); if (!ul) return;
  if (!S.positions.length) {
    $('#portSummary').innerHTML = '';
    ul.innerHTML = '<li class="empty">Aucune position.<br>Ajoutez ce que vous détenez (BTC, actions, USDC…) pour suivre sa valeur et vos gains en direct.</li>';
    return;
  }
  let total = 0, totalCost = 0, costValue = 0, nCost = 0, unknown = false;
  const rows = S.positions.map((p) => {
    const q = S.quotes[p.symbol]; const cur = q?.currency || '';
    const value = q ? p.qty * q.price : null;
    const vEur = value != null ? toEur(value, cur) : null;
    if (vEur != null) total += vEur; else unknown = true;
    let pnl = null, pnlPct = null;
    if (p.cost && q) {
      pnl = (q.price - p.cost) * p.qty; pnlPct = (q.price / p.cost - 1) * 100;
      const cE = toEur(p.cost * p.qty, cur);
      if (cE != null && vEur != null) { totalCost += cE; costValue += vEur; nCost++; }
    }
    const day = q && vEur != null ? vEur * q.change_pct / (100 + q.change_pct) : null;
    return { idx: S.positions.indexOf(p), p, q, cur, value, vEur, pnl, pnlPct, pnlEur: p.cost && vEur != null ? vEur - (toEur(p.cost * p.qty, cur) ?? vEur) : null, day };
  });
  const totalPnl = nCost && totalCost ? costValue - totalCost : null;
  const segs = rows.filter((r) => r.vEur > 0).map((r) => `<span style="flex:${r.vEur};background:hsl(${hue(baseOf(r.p.symbol))} 55% 52%)" title="${esc(shortSym(r.p.symbol))} ${(r.vEur / total * 100).toFixed(1)} %"></span>`).join('');
  $('#portSummary').innerHTML = `<div class="ps-label">Valeur totale</div>
    <div class="ps-total">${PV(money(total, 2))}${unknown ? ' <span class="dim small">(+ positions sans cours)</span>' : ''}</div>
    ${totalPnl != null ? `<div class="${totalPnl >= 0 ? 'up' : 'down'} ps-pnl pv">${totalPnl >= 0 ? '+' : ''}${money(totalPnl, 2)} (${fmtPct(totalPnl / totalCost * 100)})${nCost < S.positions.length ? ' <span class="dim small">sur les positions avec prix d\'achat</span>' : ''}</div>` : ''}
    <div class="ps-bar">${segs}</div>
    <div class="dim small">${esc(fxNote())}</div>`;
  // tri (même réglage que le tableau de l'accueil) et filtre par plateforme
  const srt = store.get('port_sort', null);
  const KEYS = { sym: (r) => shortSym(r.p.symbol), plat: (r) => r.p.platform || null, value: (r) => r.vEur, day: (r) => r.day, dayPct: (r) => r.q?.change_pct ?? null, gain: (r) => r.pnlEur, gainPct: (r) => r.pnlPct, qty: (r) => r.p.qty, share: (r) => r.vEur };
  if (srt && KEYS[srt.col]) {
    const key = KEYS[srt.col];
    rows.sort((a, b) => { const x = key(a), y = key(b);
      if (x == null && y == null) return 0; if (x == null) return 1; if (y == null) return -1;
      return (typeof x === 'string' ? x.localeCompare(y) : x - y) * srt.dir; });
  }
  const plats = platforms();
  if (S.platFilter != null && !plats.includes(S.platFilter) && !(S.platFilter === '' && S.positions.some((p) => !p.platform))) S.platFilter = null;
  const shown = S.platFilter != null ? rows.filter((r) => (r.p.platform || '') === S.platFilter) : rows;
  const sortBtns = [['value', 'Valeur'], ['dayPct', 'Jour'], ['gain', 'Gain'], ['sym', 'Nom'], ['plat', 'Plateforme']];
  const curCol = srt && KEYS[srt.col] ? (srt.col === 'share' ? 'value' : srt.col === 'day' ? 'dayPct' : srt.col === 'gainPct' ? 'gain' : srt.col) : null;
  $('#portTools').innerHTML = `<div class="pt-row"><span class="small dim">${esc(t('Trier'))}</span>
      ${sortBtns.map(([k, l]) => `<button class="pt-chip ${curCol === k ? 'active' : ''}" data-psort="${k}">${esc(t(l))}${curCol === k ? `<i class="sort-ar">${srt.dir > 0 ? '▲' : '▼'}</i>` : ''}</button>`).join('')}</div>
    ${plats.length ? `<div class="pt-row"><span class="small dim">${esc(t('Plateforme'))}</span>
      <button class="pt-chip ${S.platFilter == null ? 'active' : ''}" data-pplat="__all">${esc(t('Toutes'))}</button>
      ${plats.map((k) => `<button class="pt-chip ${S.platFilter === k ? 'active' : ''}" data-pplat="${esc(k)}">${esc(k)}</button>`).join('')}
      ${S.positions.some((p) => !p.platform) ? `<button class="pt-chip ${S.platFilter === '' ? 'active' : ''}" data-pplat="">${esc(t('Non précisée'))}</button>` : ''}</div>` : ''}`;
  ul.innerHTML = shown.map(({ idx, p, q, cur, value, vEur, pnl, pnlPct }) => `
    <li class="p-item" data-i="${idx}">
      ${logoHtml(p.symbol)}
      <div class="w-txt"><div class="w-sym">${esc(shortSym(p.symbol))}${p.platform ? ` <span class="plat-tag">${esc(p.platform)}</span>` : ''}${p.wallets?.length ? `<span class="link-tag" title="${esc(t('Quantité suivie automatiquement sur la blockchain'))}">🔗</span>` : ''}</div><div class="w-name"${p.note ? ` title="${esc(p.note)}"` : ''}>${PV(fmt(p.qty, p.qty % 1 ? Math.min(8, Math.max(2, (String(p.qty).split('.')[1] || '').length)) : 0))} × ${q ? moneyFrom(q.price, cur) : '…'}${p.note ? ' · ' + linkify(p.note) : ''}</div></div>
      <div class="right"><div class="w-price pv">${vEur != null ? money(vEur) : value != null ? fmt(value, 2) + ' ' + curSym(cur) : '…'}</div>
      <div class="small ${pnl == null ? 'dim' : pnl >= 0 ? 'up' : 'down'}">${pnl == null ? (vEur != null && total ? fmt(vEur / total * 100, 1) + ' % du total' : '') : `${PV(toEur(pnl, cur) != null ? moneySigned(toEur(pnl, cur)) : (pnl >= 0 ? '+' : '') + fmt(pnl, 2))} (${fmtPct(pnlPct)})`}</div></div>
    </li>`).join('');
}
const posDlg = $('#posDlg'); let posEdit = -1;
// ---------- sélecteur de symbole avec recherche et logos
const pick = { sym: '', name: '', items: [], sel: 0, q: '' };
function pickLabel(sym, name) { return sym ? `${shortSym(sym)} — ${name || shortSym(sym)}` : ''; }
function setPick(sym, name) {
  pick.sym = sym; pick.name = name || shortSym(sym);
  $('#posSym').value = sym;
  $('#posSymInput').value = pickLabel(sym, pick.name);
  $('#posSymLogo').innerHTML = sym ? logoHtml(sym) : '';
  $('#posSymErr').textContent = '';
}
function pickLocal(q) {
  const ql = q.toLowerCase();
  const seen = new Set(), out = [];
  const add = (sym, name, tag) => { if (sym && !seen.has(sym) && (!ql || sym.toLowerCase().includes(ql) || (name || '').toLowerCase().includes(ql))) { seen.add(sym); out.push({ symbol: sym, name, tag }); } };
  S.positions.forEach((p) => add(p.symbol, p.name, t('Portefeuille')));
  S.watch.forEach((w) => add(w.symbol, w.name, t('Ma liste')));
  return out;
}
function renderPick() {
  const ul = $('#posSymList');
  ul.innerHTML = pick.items.length ? pick.items.map((r, i) => `<li role="option" class="${i === pick.sel ? 'sel' : ''}" data-i="${i}">
      ${logoHtml(r.symbol)}<span class="sp-n"><b>${esc(shortSym(r.symbol))}</b><small>${esc(r.name || '')}</small></span>
      <span class="sp-tag">${esc(r.tag || KIND[r.kind] && t(KIND[r.kind]) || r.exchange || '')}</span></li>`).join('')
    : `<li class="sp-empty">${esc(t(pick.q ? 'Aucun résultat' : 'Tapez un nom ou un symbole'))}</li>`;
  ul.hidden = false;
  ul.querySelector('.sel')?.scrollIntoView({ block: 'nearest' });
}
const posPickSearch = debounce(async (q) => {
  if (q.length < 2) return;
  try {
    const res = await api('/search?q=' + encodeURIComponent(q));
    if (pick.q !== q) return;
    const have = new Set(pick.items.map((x) => x.symbol));
    pick.items = pick.items.concat(res.filter((r) => !have.has(r.symbol)).slice(0, 12));
    renderPick();
  } catch {}
}, 280);
function pickInput() {
  const raw = $('#posSymInput').value.trim();
  const q = raw === pickLabel(pick.sym, pick.name) ? '' : raw;
  pick.q = q; pick.sel = 0; pick.items = pickLocal(q);
  renderPick(); if (q) posPickSearch(q);
}
$('#posSymInput').addEventListener('focus', (e) => { e.target.select(); pickInput(); });
$('#posSymInput').addEventListener('input', pickInput);
$('#posSymInput').addEventListener('keydown', (e) => {
  const ul = $('#posSymList');
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); if (ul.hidden) pickInput(); pick.sel = Math.max(0, Math.min(pick.items.length - 1, pick.sel + (e.key === 'ArrowDown' ? 1 : -1))); renderPick(); }
  else if (e.key === 'Enter' && !ul.hidden) { e.preventDefault(); const r = pick.items[pick.sel]; if (r) { setPick(r.symbol, r.name); ul.hidden = true; $('#posQty').focus(); } }
  else if (e.key === 'Escape' && !ul.hidden) { e.preventDefault(); e.stopPropagation(); ul.hidden = true; setPick(pick.sym, pick.name); }
});
$('#posSymList').addEventListener('pointerdown', (e) => {
  const li = e.target.closest('[data-i]'); if (!li) return;
  e.preventDefault();   // garde le focus, évite la fermeture par « blur »
  const r = pick.items[+li.dataset.i]; setPick(r.symbol, r.name); $('#posSymList').hidden = true; $('#posQty').focus();
});
$('#posSymInput').addEventListener('blur', () => setTimeout(() => { $('#posSymList').hidden = true; if (pick.sym) setPick(pick.sym, pick.name); }, 120));
// ---------- note qui s'agrandit avec son contenu
function autogrow(el) { el.style.height = 'auto'; el.style.height = Math.min(el.scrollHeight + 2, 220) + 'px'; }
$$('textarea.autogrow').forEach((el) => el.addEventListener('input', () => autogrow(el)));

// plateformes : celles déjà utilisées (les plus fréquentes d'abord) + quelques suggestions courantes
const PLAT_SUGGEST = ['Ledger', 'Trezor', 'Coinbase', 'Binance', 'Kraken', 'Bitvavo', 'Meria', 'Talisman', 'MetaMask', 'Trade Republic', 'Degiro', 'Bolero', 'Revolut', 'Interactive Brokers', 'Saxo', 'Keytrade'];
function platforms() {
  const n = {}; S.positions.forEach((p) => { const k = (p.platform || '').trim(); if (k) n[k] = (n[k] || 0) + 1; });
  return Object.keys(n).sort((a, b) => n[b] - n[a] || a.localeCompare(b));
}
$('#posPlatChips').addEventListener('click', (e) => { const b = e.target.closest('[data-plat]'); if (b) { $('#posPlat').value = b.dataset.plat; $('#posPlat').dispatchEvent(new Event('input', { bubbles: true })); } });
// ---------- historique des achats (DCA) : quantité et prix moyen en sont déduits (même calcul que le serveur)
let posOps = [], opKind = 'buy';
function computeOps(ops) {
  let qty = 0, held = 0, spent = 0, priced = true;
  for (const o of ops) {
    if (o.kind === 'sell') { if (held > 0) { const part = Math.min(1, o.qty / held); spent -= spent * part; held -= Math.min(o.qty, held); } qty -= o.qty; }
    else { qty += o.qty; held += o.qty; if (o.price != null) spent += o.price * o.qty + (o.fee || 0); else priced = false; }
  }
  return { qty: Math.max(0, Math.round(qty * 1e10) / 1e10), cost: priced && held > 0 ? spent / held : null, spent };
}
const numIn = (x) => (x == null || !isFinite(x) ? '' : String(+(+x).toPrecision(10)).replace('.', ','));
const sortOps = () => posOps.sort((a, b) => (a.date || '').localeCompare(b.date || ''));
function posCur() { return S.quotes[$('#posSym').value]?.currency || ''; }
function renderOps() {
  const cur = curSym(posCur());
  $$('.op-cur').forEach((e) => { e.textContent = cur ? '(' + cur + ')' : ''; });
  const dfmt = (d) => (d ? new Date(d + 'T12:00:00').toLocaleDateString(LOC, { day: 'numeric', month: 'short', year: 'numeric' }) : t('Avant le suivi'));
  $('#opList').innerHTML = posOps.map((o, i) => `<li class="op ${o.kind}">
      <span class="op-d">${esc(dfmt(o.date))}</span>
      <span class="op-q ${o.kind === 'sell' ? 'down' : 'up'}">${o.kind === 'sell' ? '−' : '+'}${fmt(o.qty, o.qty % 1 ? Math.min(8, (String(o.qty).split('.')[1] || '').length) : 0)}</span>
      <span class="op-p">${o.price != null ? '× ' + fmtShort(o.price) + ' ' + esc(cur) : ''}${o.fee ? ` <small class="dim">+ ${fmtShort(o.fee)} ${esc(t('frais'))}</small>` : ''}</span>
      <span class="op-pl">${esc(o.platform || '')}</span>
      <button type="button" class="btn tiny" data-opdel="${i}" title="${esc(t('Supprimer'))}">✕</button></li>`).join('');
  $('#posOpsJson').value = JSON.stringify(posOps);
  const has = posOps.length > 0;
  $('#posQty').readOnly = $('#posCost').readOnly = has;
  $('#posCalcHint').hidden = !has;
  if (typeof posWallets !== 'undefined' && posWallets.length) { $('#posQty').readOnly = true; $('#posCalcHint').hidden = false; }
  if (has) { const c = computeOps(posOps); $('#posQty').value = numIn(c.qty); $('#posCost').value = c.cost != null ? numIn(c.cost) : ''; }
  if (posWallets.length) renderWallets();   // la blockchain fait foi pour la quantité
}
function opOpen(on) {
  $('#opForm').hidden = !on; $('#opAddBtn').hidden = on; $('#opErr').textContent = '';
  if (!on) return;
  setOpKind('buy');
  $('#opDate').value = new Date().toISOString().slice(0, 10);
  $('#opPlat').value = $('#posPlat').value;
  ['opQty', 'opPrice', 'opTotal', 'opFee'].forEach((id) => { $('#' + id).value = ''; });
  const q = S.quotes[$('#posSym').value]; $('#opPrice').placeholder = q ? numIn(q.price) : '';
  opPreview(); renderOps();
}
function setOpKind(k) { opKind = k; $$('#opKind button').forEach((b) => b.classList.toggle('active', b.dataset.k === k)); $('#opSave').textContent = t("Ajouter à l'historique"); }
function opVals() {
  const n = (id) => { const v = parsePrice($('#' + id).value); return v > 0 ? v : null; };
  let qty = n('opQty'), price = n('opPrice'), total = n('opTotal');
  if (qty && price && !total) total = qty * price;
  else if (qty && total && !price) price = total / qty;
  else if (price && total && !qty) qty = total / price;
  return { qty, price, total, fee: n('opFee') };
}
function opPreview() {   // la valeur manquante s'affiche en gris dans sa case
  const v = opVals(), set = (id, x) => { if (!$('#' + id).value) $('#' + id).placeholder = x ? '= ' + numIn(+x.toPrecision(8)) : ''; };
  set('opQty', v.qty); set('opTotal', v.total);
  if (!$('#opPrice').value) { const q = S.quotes[$('#posSym').value]; $('#opPrice').placeholder = v.price && $('#opQty').value && $('#opTotal').value ? '= ' + numIn(+v.price.toPrecision(8)) : q ? numIn(q.price) : ''; }
}
['opQty', 'opPrice', 'opTotal', 'opFee'].forEach((id) => $('#' + id).addEventListener('input', opPreview));
$('#opKind').addEventListener('click', (e) => { const b = e.target.closest('[data-k]'); if (b) setOpKind(b.dataset.k); });
$('#opAddBtn').addEventListener('click', () => opOpen(true));
$('#opCancel').addEventListener('click', () => opOpen(false));
$('#opList').addEventListener('click', (e) => { const b = e.target.closest('[data-opdel]'); if (b) { posOps.splice(+b.dataset.opdel, 1); renderOps(); } });
$('#opSave').addEventListener('click', () => {
  const v = opVals();
  if (!v.qty) { $('#opErr').textContent = t('Indiquez la quantité, ou le montant et le prix unitaire.'); return; }
  if (!v.price && opKind === 'buy' && !confirm(t("Sans prix, le prix moyen d'achat ne pourra pas être calculé. Ajouter quand même ?"))) return;
  if (!posOps.length) {   // première opération sur une position existante : on garde ce qui était déjà détenu comme « solde de départ »
    const q0 = parsePrice($('#posQty').value), c0 = parsePrice($('#posCost').value);
    if (q0 > 0) posOps.push({ id: uid(), date: '', kind: 'start', qty: q0, price: c0 > 0 ? c0 : null, fee: null, platform: $('#posPlat').value.trim(), note: '' });
  }
  if (opKind === 'sell' && v.qty > computeOps(posOps).qty + 1e-12) { $('#opErr').textContent = t('Vous vendez plus que la quantité détenue.'); return; }
  posOps.push({ id: uid(), date: $('#opDate').value, kind: opKind, qty: v.qty, price: v.price, fee: v.fee, platform: $('#opPlat').value.trim(), note: '' });
  sortOps();
  if (!$('#posPlat').value.trim() && $('#opPlat').value.trim()) $('#posPlat').value = $('#opPlat').value.trim();
  opOpen(false); renderOps();
});

// ---------- adresses suivies (Ledger, lecture seule)
let posWallets = [], wAssets = null;
const CHAIN_NAME = { btc: 'Bitcoin', eth: 'Ethereum', bsc: 'BNB Smart Chain', sol: 'Solana', tao: 'Bittensor', near: 'NEAR', dot: 'Polkadot',
  polygon: 'Polygon', arbitrum: 'Arbitrum', base: 'Base', optimism: 'Optimism', avax: 'Avalanche', ltc: 'Litecoin', doge: 'Dogecoin', xrp: 'XRP Ledger',
  tron: 'Tron', atom: 'Cosmos', ada: 'Cardano', xlm: 'Stellar', ton: 'TON', sui: 'Sui', aptos: 'Aptos' };
const W_HINT = {
  btc: "Mieux qu'une adresse : la clé publique du compte (xpub ou zpub), qui couvre toutes ses adresses. Dans Ledger Live : le compte → ⋯ → Modifier le compte → Avancé.",
  eth: "L'adresse 0x… de votre compte Ethereum dans Ledger Live (Recevoir).",
  bsc: "L'adresse 0x… de votre compte BNB Smart Chain dans Ledger Live (Recevoir).",
  sol: "L'adresse de votre compte Solana dans Ledger Live (Recevoir). Les SOL stakés se suivent à part : jeton « SOL stakés ».",
  polygon: "La même adresse 0x que sur Ethereum (Ledger Live → Recevoir).",
  arbitrum: "La même adresse 0x que sur Ethereum.", base: "La même adresse 0x que sur Ethereum.", optimism: "La même adresse 0x que sur Ethereum.",
  avax: "L'adresse 0x de la C-Chain d'Avalanche (la même que sur Ethereum dans Ledger Live).",
  ltc: "Votre adresse Litecoin (ltc1…, L… ou M…). Une adresse à la fois.", doge: "Votre adresse Dogecoin (D…).",
  xrp: "Votre adresse XRP (r…).", tron: "Votre adresse Tron (T…). Les USDT (TRC20) se suivent à part.",
  atom: "Votre adresse Cosmos (cosmos1…). Les ATOM stakés se suivent à part.",
  ada: "Une adresse Cardano (addr1…) ou de staking (stake1…) : tout le compte est compté, récompenses comprises.",
  xlm: "Votre adresse Stellar (G…).", ton: "Votre adresse TON (EQ… ou UQ…).",
  sui: "Votre adresse Sui (0x… de 66 caractères). Les SUI stakés se suivent à part.", aptos: "Votre adresse Aptos (0x… de 66 caractères).",
  dot: "Votre adresse Polkadot (1…, Ledger Live → Recevoir). Les DOT stakés directement sont compris ; ceux placés dans un pool de nomination ne le sont pas.",
  near: "L'adresse de votre compte NEAR (Ledger Live → Recevoir) : 64 caractères, ou un nom en .near. Les NEAR stakés se suivent à part : jeton « NEAR stakés ».",
  tao: "L'adresse 5… de votre portefeuille Bittensor. Libre et staké sont comptés. Il faut une clé gratuite Taostats.",
};
function wGuess(sym) {
  const b = shortSym(sym || '').toUpperCase();
  if (b.startsWith('BTC')) return ['btc', 'native']; if (b.startsWith('ETH')) return ['eth', 'native']; if (b.startsWith('BNB')) return ['bsc', 'native'];
  if (b.startsWith('CAKE')) return ['bsc', 'CAKE']; if (b.startsWith('SOL')) return ['sol', 'native']; if (b.startsWith('TAO')) return ['tao', 'native']; if (b.startsWith('NEAR')) return ['near', 'native'];
  for (const [k, c] of [['DOT', 'dot'], ['POL', 'polygon'], ['MATIC', 'polygon'], ['AVAX', 'avax'], ['LTC', 'ltc'], ['DOGE', 'doge'], ['XRP', 'xrp'], ['TRX', 'tron'], ['ATOM', 'atom'], ['ADA', 'ada'], ['XLM', 'xlm'], ['TON', 'ton'], ['SUI', 'sui'], ['APT', 'aptos'], ['ARB', 'arbitrum'], ['OP', 'optimism']])
    if (b.startsWith(k)) return [c, ['ARB', 'OP'].includes(k) ? k : 'native'];
  if (b.startsWith('USDC')) return ['eth', 'USDC']; if (b.startsWith('USDT')) return ['eth', 'USDT'];
  return ['btc', 'native'];
}
function wFillAssets(chain, sel) {
  const list = (wAssets || []).filter((a) => a.chain === chain);
  $('#wAsset').innerHTML = list.map((a) => `<option value="${esc(a.asset)}">${esc(a.asset === 'native' ? t('Monnaie du réseau') + ' · ' + a.label : a.label)}</option>`).join('');
  if (sel) $('#wAsset').value = sel;
  $('#wHint').textContent = t(W_HINT[chain] || '');
  $('#wTao').hidden = chain !== 'tao';
}
const shortAddr = (a) => (a.length > 16 ? a.slice(0, 8) + '…' + a.slice(-6) : a);
const qtyTxt = (q) => fmt(q, Math.min(8, Math.max(2, (String(+q.toFixed(8)).split('.')[1] || '').length)));
function renderWallets() {
  $('#wList').innerHTML = posWallets.map((w, i) => `<li class="op w-item">
      <span class="op-d">${esc(CHAIN_NAME[w.chain] || w.chain)}${w.asset !== 'native' ? ' · ' + esc(w.asset) : ''}</span>
      <button type="button" class="op-pl mono w-copy" data-wcopy="${i}" title="${esc(t('Copier l\'adresse complète'))} : ${esc(w.address)}">${esc(shortAddr(w.address))} ⧉</button>
      <span class="op-q ${w.error ? 'down' : ''}" title="${esc(w.error || '')}">${w.error ? '⚠ ' + esc(t('erreur de lecture')) : w.last != null ? qtyTxt(w.last) : '…'}</span>
      <span></span><button type="button" class="btn tiny" data-wdel="${i}" title="${esc(t('Retirer'))}">✕</button></li>`).join('');
  const has = posWallets.length > 0;
  $('.w-intro').hidden = has;
  $('#posOpsJson').value = JSON.stringify([posOps, posWallets]);
  if (has) {
    $('#posQty').readOnly = true; $('#posCalcHint').hidden = false;
    $('#posCalcHint').textContent = t('Quantité lue sur la blockchain : elle se met à jour toute seule toutes les 15 minutes.');
    if (posWallets.every((w) => w.last != null)) $('#posQty').value = numIn(posWallets.reduce((x, w) => x + w.last, 0));
  } else {
    $('#posCalcHint').textContent = t("Calculés à partir de l'historique des achats ci-dessous.");
    if (!posOps.length) { $('#posQty').readOnly = false; $('#posCalcHint').hidden = true; }
  }
}
// une adresse déjà connue pour ce réseau (dans cette position ou une autre), pour ne pas devoir la recopier
const EVM_CHAINS = ['eth', 'bsc', 'polygon', 'arbitrum', 'base', 'optimism', 'avax'];
function knownAddr(chain) {
  const same = (c) => c === chain || (EVM_CHAINS.includes(c) && EVM_CHAINS.includes(chain));
  const all = [...posWallets, ...S.positions.flatMap((p) => p.wallets || [])];
  return all.find((w) => w.chain === chain)?.address || all.find((w) => same(w.chain))?.address || '';
}
let wAuto = '';
function wPrefill() {
  const cur = $('#wAddr').value.trim();
  if (cur && cur !== wAuto) return;   // l'utilisateur a tapé autre chose : on n'y touche pas
  wAuto = knownAddr($('#wChain').value);
  $('#wAddr').value = wAuto;
  $('#wHint').textContent = (wAuto ? t('Adresse déjà connue reprise automatiquement. Vous pouvez la remplacer.') + ' ' : '') + t(W_HINT[$('#wChain').value] || '');
}
async function wOpen(on) {
  $('#wForm').hidden = !on; $('#wAddBtn').hidden = on; $('#wErr').textContent = '';
  if (!on) return;
  if (!wAssets) { try { wAssets = await api('/wallets/assets'); } catch { wAssets = []; } }
  const [c, a] = wGuess($('#posSym').value);
  $('#wChain').value = c; wFillAssets(c, a); $('#wAddr').value = ''; $('#wTaoKey').value = ''; wAuto = '';
  // un jeton de ce réseau est déjà relié ici : on propose d'office le suivant
  if (posWallets.some((w) => w.chain === c && w.asset === $('#wAsset').value)) {
    const linked = (v) => posWallets.some((w) => w.chain === c && w.asset === v), base = tickBase($('#posSym').value || '');
    const same = (wAssets || []).find((x) => x.chain === c && x.ticker === base && !linked(x.asset));   // ex. ETH staké Kiln pour une ligne ETH
    const free = same ? { value: same.asset } : [...$('#wAsset').options].find((o) => !linked(o.value));
    if (free) $('#wAsset').value = free.value;
  }
  wPrefill();
  if (!$('#wAddr').value) $('#wAddr').focus(); else $('#wAsset').focus();
}
$('#wAddBtn').addEventListener('click', () => wOpen(true));
$('#wCancel').addEventListener('click', () => wOpen(false));
$('#wChain').addEventListener('change', (e) => { wFillAssets(e.target.value); wPrefill(); });
$('#wList').addEventListener('click', async (e) => {
  const c = e.target.closest('[data-wcopy]'); if (!c) return;
  const a = posWallets[+c.dataset.wcopy]?.address || '';
  try { await navigator.clipboard.writeText(a); toast(t('Adresse copiée')); }
  catch { window.prompt(t('Copiez l\'adresse :'), a); }
});
$('#wList').addEventListener('click', (e) => { const b = e.target.closest('[data-wdel]'); if (b) { posWallets.splice(+b.dataset.wdel, 1); renderWallets(); renderOps(); } });
$('#wSave').addEventListener('click', async () => {
  const chain = $('#wChain').value, asset = $('#wAsset').value, address = $('#wAddr').value.trim();
  if (!address) { $('#wErr').textContent = t('Collez une adresse.'); return; }
  const btn = $('#wSave'); btn.disabled = true; btn.textContent = t('Vérification…'); $('#wErr').textContent = '';
  try {
    if (chain === 'tao' && $('#wTaoKey').value.trim()) await api('/wallets/taostats', { method: 'PUT', body: { key: $('#wTaoKey').value.trim() } });
    const r = await api('/wallets/check', { method: 'POST', body: { chain, address, asset } });
    posWallets.push({ id: uid().replace(/[^a-z0-9]/gi, ''), chain, address, asset, last: r.balance, checked: 0, error: '' });
    wOpen(false); renderWallets();
    toast(t('Adresse reliée : solde lu {0}', qtyTxt(r.balance)));
  } catch (x) { $('#wErr').textContent = t(x.message); }
  finally { btn.disabled = false; btn.textContent = t('Vérifier et relier'); }
});

// ---------- explorer une adresse : tout ce qu'elle contient, puis « Suivre » ligne par ligne
const exDlg = $('#exDlg'); let exData = null; const exSymCache = {}; let exSel = new Set();
const tickBase = (sym) => baseOf(sym).toUpperCase();
function exKnownSym(ticker) {   // un symbole déjà connu (portefeuille, liste) pour ce ticker
  const T = ticker.toUpperCase();
  return S.positions.find((p) => tickBase(p.symbol) === T)?.symbol || S.watch.find((w) => tickBase(w.symbol) === T)?.symbol || null;
}
function exTracked(it) {
  return S.positions.some((p) => (p.wallets || []).some((w) => w.chain === it.chain && w.asset === it.asset && w.address === exData.address));
}
function openExplore(addr = '') {
  $('#exPlatList').innerHTML = [...new Set([...platforms(), ...PLAT_SUGGEST])].map((p) => `<option value="${esc(p)}">`).join('');
  $('#exPlat').value = store.get('ex_plat', 'Ledger');
  $('#exAddr').value = addr; $('#exErr').textContent = ''; $('#exRes').hidden = !exData || !!addr; $('#exTao').hidden = true;
  if (!exDlg.open) exDlg.showModal();
  if (addr) exRun(); else $('#exAddr').focus();
}
function renderExplore() {
  const d = exData; if (!d) return;
  let total = 0, priced = 0;
  $('#exList').innerHTML = d.items.map((it, i) => {
    const sym = it.asset ? exKnownSym(it.ticker) || exSymCache[it.ticker]?.symbol : null, q = sym && S.quotes[sym];
    const val = q && isFinite(it.balance) ? toEur(it.balance * q.price, q.currency) : null;
    if (val != null) { total += val; priced++; }
    const tracked = it.asset && exTracked(it);
    const act = !it.asset ? `<span class="small dim">${esc(t(it.note || 'non suivable'))}</span>`
      : tracked ? `<span class="small dim">✓ ${esc(t('Suivie'))}</span>`
      : `<label class="ex-ck" title="${esc(t('Cocher pour suivre'))}"><input type="checkbox" data-exck="${i}" ${exSel.has(i) ? 'checked' : ''}><span>${esc(t('Suivre'))}</span></label>`;
    return `<li class="ex-item">
      ${logoHtml(sym || 'BINANCE:' + it.ticker + 'EUR')}
      <span class="ex-n"><b>${esc(t(it.label))}</b><small>${esc(CHAIN_NAME[it.chain] || it.chain)}${it.asset && it.note ? ' · ' + esc(it.note) : ''}</small></span>
      <span class="ex-q"><span class="mono pv">${isFinite(it.balance) ? esc(qtyTxt(it.balance)) : '—'}</span><small class="pv">${val != null ? esc(money(val)) : ''}</small></span>
      <span class="ex-a">${act}</span></li>`;
  }).join('');
  const errs = (d.errors || []).map((e) => `${CHAIN_NAME[e.chain] || e.chain} : ${t(e.error)}`);
  $('#exSum').innerHTML = esc(t('{0} · {1} ligne(s)', shortAddr(d.address), d.items.length)) + (priced ? ' · ' + esc(t('valeur connue')) + ' <b class="pv">' + esc(money(total)) + '</b>' : '') + (errs.length ? '<br><span class="down">⚠ ' + esc(errs.join(' · ')) + '</span>' : '');
  $('#exRes').hidden = false;
  exBar();
}
function exBar() {   // barre du bas : tout cocher / décocher, suivre la sélection
  const can = exData.items.map((it, i) => i).filter((i) => exData.items[i].asset && !exTracked(exData.items[i]));
  $('#exBar').hidden = !can.length;
  $('#exAll').checked = can.length > 0 && can.every((i) => exSel.has(i));
  $('#exAll').indeterminate = !$('#exAll').checked && can.some((i) => exSel.has(i));
  $('#exFollowSel').disabled = !exSel.size;
  $('#exFollowSel').textContent = exSel.size ? t('Suivre la sélection ({0})', exSel.size) : t('Suivre la sélection');
}
async function exRun() {
  const address = $('#exAddr').value.trim();
  if (!address) { $('#exErr').textContent = t('Collez une adresse.'); return; }
  const btn = $('#exGo'); btn.disabled = true; btn.textContent = t('Lecture…'); $('#exErr').textContent = '';
  try {
    if (!$('#exTao').hidden && $('#exTaoKey').value.trim()) await api('/wallets/taostats', { method: 'PUT', body: { key: $('#exTaoKey').value.trim() } });
    exData = await api('/wallets/explore', { method: 'POST', body: { address } });
    exSel = new Set(exData.items.map((it, i) => i).filter((i) => { const it = exData.items[i]; return it.asset && it.balance > 0 && !exTracked(it); }));
    $('#exTao').hidden = true;
    renderExplore();
    const miss = exData.items.filter((it) => it.asset && !exKnownSym(it.ticker)).map((it) => it.ticker);
    if (miss.length) { refreshQuotesFor(miss).then(renderExplore); }
  } catch (x) {
    $('#exRes').hidden = true;
    $('#exErr').textContent = t(x.message);
    if (/Taostats/.test(x.message)) { $('#exTao').hidden = false; $('#exTaoKey').focus(); }
  } finally { btn.disabled = false; btn.textContent = t('Lire'); }
}
async function exFindSym(ticker) {   // symbole de cours pour ce ticker : déjà connu, sinon recherche
  const k = exKnownSym(ticker); if (k) return { symbol: k, name: S.positions.find((p) => p.symbol === k)?.name || S.watch.find((w) => w.symbol === k)?.name };
  if (ticker in exSymCache) return exSymCache[ticker];
  let r = null;
  try {
    const res = await api('/search?q=' + encodeURIComponent(ticker));
    r = res.find((x) => tickBase(x.symbol) === ticker.toUpperCase() && /EUR$/.test(x.symbol)) || res.find((x) => tickBase(x.symbol) === ticker.toUpperCase()) || null;
  } catch {}
  return (exSymCache[ticker] = r);
}
async function refreshQuotesFor(tickers) {   // cours des jetons trouvés, pour afficher une valeur
  const syms = (await Promise.all([...new Set(tickers)].map(exFindSym))).filter(Boolean).map((r) => r.symbol).filter((s) => !S.quotes[s]);
  if (!syms.length) return;
  try { S.quotes = { ...S.quotes, ...(await api('/quotes?symbols=' + encodeURIComponent(syms.join(',')))) }; } catch {}
}
$('#exploreBtn').addEventListener('click', () => openExplore());
$('#wExplore').addEventListener('click', (e) => { e.preventDefault(); const a = $('#wAddr').value.trim() || posWallets[0]?.address || ''; posDlg.close(); openExplore(a); });
$('#exForm').addEventListener('submit', (e) => { e.preventDefault(); exRun(); });
$('#exList').addEventListener('change', (e) => { const c = e.target.closest('[data-exck]'); if (!c) return; c.checked ? exSel.add(+c.dataset.exck) : exSel.delete(+c.dataset.exck); exBar(); });
$('#exAll').addEventListener('change', (e) => {
  exSel = new Set(e.target.checked ? exData.items.map((it, i) => i).filter((i) => exData.items[i].asset && !exTracked(exData.items[i])) : []);
  renderExplore();
});
// suivre tout ce qui est coché d'un coup : l'adresse rejoint la position existante de la même crypto, sinon une position est créée
$('#exFollowSel').addEventListener('click', async () => {
  const btn = $('#exFollowSel'); btn.disabled = true; btn.textContent = t('Préparation…');
  const before = snapPositions(), done = [], miss = [];
  const plat = $('#exPlat').value.trim().slice(0, 40); store.set('ex_plat', plat);
  for (const i of [...exSel].sort((a, b) => a - b)) {
    const it = exData.items[i]; if (!it || !it.asset || exTracked(it)) continue;
    const r = await exFindSym(it.ticker);
    if (!r) { miss.push(it.ticker); continue; }
    const w = { id: uid().replace(/[^a-z0-9]/gi, ''), chain: it.chain, address: exData.address, asset: it.asset, last: it.balance, checked: 0, error: '' };
    const p = S.positions.find((x) => x.symbol === r.symbol && !(x.ops || []).length && !(x.wallets || []).length && !(x.qty > 0))
      || S.positions.find((x) => x.symbol === r.symbol && (x.wallets || []).length);
    if (p) { p.wallets = [...(p.wallets || []), w]; p.qty = p.wallets.reduce((s, x) => s + (x.last || 0), 0); if (plat) p.platform = plat; }
    else S.positions.push({ id: uid(), symbol: r.symbol, name: r.name || exSymCache[it.ticker]?.name || it.ticker, qty: it.balance, cost: null, note: '', platform: plat, ops: [], wallets: [w] });
    done.push(it.ticker);
  }
  exSel.clear();
  if (done.length) { savePortfolio(); refreshQuotes(); setTimeout(refreshWallets, 800); undoPositions(before, esc(t('{0} ligne(s) suivie(s) : {1}', done.length, done.join(', ')))); }
  renderExplore();
  if (miss.length) $('#exErr').textContent = t('Pas de cours trouvé pour {0} : utilisez « ＋ Relier une adresse » dans une position.', miss.join(', '));
});

function openPosDialog(i = -1, buy = false) {
  posEdit = i; const p = S.positions[i];
  posOps = (p?.ops || []).map((o) => ({ ...o }));
  posWallets = (p?.wallets || []).map((w) => ({ ...w }));
  $('#wForm').hidden = true; $('#wAddBtn').hidden = false;
  if (p) setPick(p.symbol, p.name);
  else setPick(S.symbol, S.watch.find((w) => w.symbol === S.symbol)?.name || S.name);
  $('#posSymList').hidden = true;
  $('#posQty').value = p ? String(p.qty).replace('.', ',') : '';
  $('#posCost').value = p?.cost ? String(p.cost).replace('.', ',') : '';
  $('#posNote').value = p?.note || '';
  $('#posPlat').value = p?.platform || '';
  const plats = platforms();
  $('#posPlatList').innerHTML = [...new Set([...plats, ...PLAT_SUGGEST])].map((x) => `<option value="${esc(x)}">`).join('');
  $('#posPlatChips').innerHTML = plats.slice(0, 8).map((x) => `<button type="button" class="chip" data-plat="${esc(x)}">${esc(x)}</button>`).join('');
  $('#posTitle').textContent = t(p ? 'Modifier la position' : buy ? 'Nouvel achat' : 'Nouvelle position');
  $('#posDel').hidden = !p;
  $('#opForm').hidden = true; $('#opAddBtn').hidden = false;
  renderOps(); renderWallets();
  posDlg.showModal();
  $('#posSymList').hidden = true;   // showModal donne le focus au symbole : on ne déroule pas la liste d'office
  autogrow($('#posNote'));
  if (buy) { opOpen(true); $('#posSymInput').focus(); } else $('#posQty').focus();
}
// le symbole change : devise et cours proposés dans le formulaire d'achat suivent
$('#posSymInput').addEventListener('blur', () => setTimeout(() => { if (!$('#opForm').hidden) opPreview(); renderOps(); }, 160));
$('#addPosBtn').addEventListener('click', () => openPosDialog());
$('#addBuyBtn').addEventListener('click', () => openPosDialog(-1, true));
$('#portTools').addEventListener('click', (e) => {
  const s = e.target.closest('[data-psort]'), f = e.target.closest('[data-pplat]');
  if (s) {   // 1er clic : plus grand en haut (A→Z pour nom et plateforme), 2e : inverse, 3e : ordre manuel
    const col = s.dataset.psort, cur = store.get('port_sort', null), first = col === 'sym' || col === 'plat' ? 1 : -1;
    store.set('port_sort', cur?.col !== col ? { col, dir: first } : cur.dir === first ? { col, dir: -first } : null);
  }
  if (f) S.platFilter = f.dataset.pplat === '__all' ? null : f.dataset.pplat;
  if (s || f) { renderPortfolio(); renderHome(); }
});
$('#portList').addEventListener('click', (e) => { if (e.target.closest('a[href]')) return; const li = e.target.closest('[data-i]'); if (li) openPosDialog(+li.dataset.i); });
$('#posForm').addEventListener('submit', (e) => {
  e.preventDefault();
  if (!$('#opForm').hidden && (parsePrice($('#opQty').value) > 0 || parsePrice($('#opTotal').value) > 0)) { $('#opSave').click(); if (!$('#opForm').hidden) return; }   // achat saisi mais pas encore ajouté
  const qty = parsePrice($('#posQty').value); if (!(qty > 0) && !posOps.length) return toast('Quantité invalide');
  const cost = parsePrice($('#posCost').value);
  const sym = $('#posSym').value;
  if (!sym) { $('#posSymErr').textContent = t('Choisissez un symbole dans la liste'); return $('#posSymInput').focus(); }
  const name = pick.name || S.watch.find((w) => w.symbol === sym)?.name || sym;
  const plat = $('#posPlat').value.trim();
  const before = snapPositions();
  const calc = posOps.length ? computeOps(posOps) : null;
  const pos = { id: posEdit >= 0 ? S.positions[posEdit].id : uid(), symbol: sym, name, qty: calc ? calc.qty : qty, cost: calc ? calc.cost : cost > 0 ? cost : null, note: $('#posNote').value.trim(), platform: plat, ops: posOps, wallets: posWallets };
  // nouvel achat sur un symbole déjà détenu au même endroit : il rejoint la position existante au lieu d'en créer une deuxième
  const twin = posEdit < 0 && posOps.length ? S.positions.find((p) => p.symbol === sym && (p.platform || '') === plat) : null;
  if (twin) {
    const base = twin.ops?.length ? twin.ops : twin.qty > 0 ? [{ id: uid(), date: '', kind: 'start', qty: twin.qty, price: twin.cost ?? null, fee: null, platform: twin.platform || '', note: '' }] : [];
    twin.ops = [...base, ...posOps.filter((o) => o.kind !== 'start')].sort((a, b) => (a.date || '').localeCompare(b.date || ''));
    const c = computeOps(twin.ops); twin.qty = c.qty; twin.cost = c.cost;
    if (pos.note && !twin.note) twin.note = pos.note;
    undoPositions(before, esc(t('Ajouté à votre position {0}', shortSym(sym) + (plat ? ' · ' + plat : ''))));
  } else if (posEdit >= 0) { S.positions[posEdit] = pos; undoPositions(before, esc(t('Position {0} modifiée', shortSym(sym)))); }
  else { S.positions.push(pos); undoPositions(before, esc(t('Position {0} ajoutée', shortSym(sym)))); }
  posDlg.close(); savePortfolio(); refreshQuotes();
  if (posWallets.length) setTimeout(refreshWallets, 800);   // premier relevé tout de suite
});
$('#posDel').addEventListener('click', () => {
  if (posEdit < 0) return;
  const before = snapPositions(), pos = S.positions[posEdit];
  S.positions.splice(posEdit, 1); posDlg._snap = null; posDlg.close(); savePortfolio();
  undoPositions(before, esc(t('Position {0} supprimée', shortSym(pos.symbol))));
});

// ============================================================ historique du portefeuille
let phChart = null, phSeries = null;
S.phMode = store.get('ph_mode', null); S.phPer = store.get('ph_per', 365);
let phReal = [], phSimCache = null;
const dayKey = (t) => new Date(t * 1000).toISOString().slice(0, 10);
const dayTime = (k) => Math.floor(Date.parse(k + 'T00:00:00Z') / 1000);
async function loadPortHistory() {
  if (!S.positions.length) { $('#portHist').hidden = true; return; }
  $('#portHist').hidden = false;
  try { phReal = await api('/portfolio/history'); } catch { phReal = []; }
  if (!S.phMode) S.phMode = phReal.length >= 2 ? 'real' : 'sim';
  renderPortHistory();
}
// valeur passée du portefeuille actuel (mêmes quantités), à partir des cours journaliers
async function simulate() {
  const key = JSON.stringify(S.positions.map((p) => [p.symbol, p.qty]));
  if (phSimCache && phSimCache.key === key && Date.now() - phSimCache.at < 3600e3) return phSimCache.data;
  const syms = [...new Set(S.positions.map((p) => p.symbol))];
  const series = {};
  await Promise.all([...syms, 'EURUSD=X'].map(async (sym) => {
    try { const c = await api(`/candles?symbol=${encodeURIComponent(sym)}&tf=1d`); series[sym] = { cur: c.currency, m: new Map(c.candles.map((k) => [dayKey(k.time), k.close])) }; } catch {}
  }));
  const days = [...new Set(Object.entries(series).filter(([k]) => k !== 'EURUSD=X').flatMap(([, v]) => [...v.m.keys()]))].sort();
  const last = {}; let fx = null; const out = [];
  for (const d of days) {
    for (const sym of syms) { const v = series[sym]?.m.get(d); if (v != null) last[sym] = v; }
    const f = series['EURUSD=X']?.m.get(d); if (f) fx = f;
    let total = 0, ok = true;
    for (const p of S.positions) {
      const px = last[p.symbol], cur = series[p.symbol]?.cur;
      if (px == null) { ok = false; break; }
      const v = p.qty * px;
      if (cur === 'EUR') total += v; else if (cur === 'USD' && fx) total += v / fx; else { ok = false; break; }
    }
    if (ok) out.push({ time: dayTime(d), value: Math.round(total * 100) / 100 });
  }
  phSimCache = { key, at: Date.now(), data: out };
  return out;
}
async function renderPortHistory() {
  $$('#phMode button').forEach((b) => b.classList.toggle('active', b.dataset.pm === S.phMode));
  $$('#phPer button').forEach((b) => b.classList.toggle('active', +b.dataset.pp === S.phPer));
  if (!phChart) {
    phChart = LWC.createChart($('#portChart'), {
      autoSize: true, ...chartOpts(),
      layout: { background: { type: 'solid', color: T.panel }, textColor: T.dim, fontSize: 10, attributionLogo: false },
      grid: { vertLines: { visible: false }, horzLines: { color: T.sep } },
      rightPriceScale: { borderVisible: false }, timeScale: { borderVisible: false },
      handleScroll: false, handleScale: false, localization: { locale: LOC, priceFormatter: (p) => (S.privacy ? '•••' : money(p, 0)) },
    });
    phSeries = phChart.addSeries(LWC.AreaSeries, { lineColor: T.accent, topColor: alpha(T.accent, 0.3), bottomColor: alpha(T.accent, 0.02), lineWidth: 2, priceLineVisible: false });
  }
  let data;
  const token = (renderPortHistory.n = (renderPortHistory.n || 0) + 1);
  if (S.phMode === 'real') data = phReal.map((x) => ({ time: dayTime(x.date), value: x.value }));
  else { $('#portHistNote').textContent = t('Calcul…'); data = await simulate(); }
  if (token !== renderPortHistory.n) return;
  if (S.phPer) { const from = Date.now() / 1000 - S.phPer * 86400; data = data.filter((x) => x.time >= from); }
  phSeries.setData(data);
  phChart.timeScale().fitContent();
  let note = '';
  if (data.length >= 2) {
    const a = data[0].value, b = data[data.length - 1].value;
    note = (S.privacy ? t('Sur la période') + ' :' : t('Sur la période : {0}', moneySigned(b - a))) + ` (${fmtPct((b / a - 1) * 100)})`;
  }
  if (S.phMode === 'real' && phReal.length < 2) note = t("L'historique réel se remplit d'un point par jour. En attendant, la simulation montre ce qu'aurait valu votre portefeuille actuel.");
  else if (S.phMode === 'sim') note += (note ? ' · ' : '') + t('Simulation avec vos quantités actuelles.');
  $('#portHistNote').textContent = note;
}
$('#phMode').addEventListener('click', (e) => { const b = e.target.closest('[data-pm]'); if (b) { S.phMode = b.dataset.pm; store.set('ph_mode', S.phMode); renderPortHistory(); } });
$('#phPer').addEventListener('click', (e) => { const b = e.target.closest('[data-pp]'); if (b) { S.phPer = +b.dataset.pp; store.set('ph_per', S.phPer); renderPortHistory(); } });

// ============================================================ agenda : résultats et dividendes
let agenda = { at: 0, key: '', data: [] };
const isStock = (s) => !s.startsWith('BINANCE:') && !s.startsWith('^') && !s.includes('=') && !/-(USD|EUR)$/.test(s);
async function loadAgenda(force) {
  const syms = [...new Set([...S.watch.map((w) => w.symbol), ...S.positions.map((p) => p.symbol)])].filter(isStock);
  const key = syms.join(',');
  if (!force && agenda.key === key && Date.now() - agenda.at < 3600e3) return renderAgenda();
  if (!syms.length) { agenda = { at: Date.now(), key, data: [] }; return renderAgenda(); }
  $('#agendaList').innerHTML = `<li class="empty">${esc(t('Chargement…'))}</li>`;
  try { agenda = { at: Date.now(), key, data: await api('/calendar?symbols=' + encodeURIComponent(key)) }; } catch { agenda.data = []; }
  renderAgenda();
}
function agendaEvents() {
  const today = Date.now() / 1000 - 86400;
  const ev = [];
  for (const c of agenda.data) {
    const cur = curSym(c.currency);
    const lastDiv = c.last_dividends?.[0]?.[1];
    if (c.earnings && c.earnings >= today) ev.push({ t: c.earnings, sym: c.symbol, kind: 'earn', txt: t('Résultats') + (c.earnings_estimate != null ? ' · ' + t('BPA attendu {0}', fmt(c.earnings_estimate, 2) + ' ' + cur) : '') });
    if (c.ex_dividend && c.ex_dividend >= today) ev.push({ t: c.ex_dividend, sym: c.symbol, kind: 'div', txt: t('Détachement du dividende') + (lastDiv ? ' · ' + fmt(lastDiv, 2) + ' ' + cur : '') });
    if (c.dividend_date && c.dividend_date >= today) ev.push({ t: c.dividend_date, sym: c.symbol, kind: 'pay', txt: t('Versement du dividende') });
  }
  ev.sort((a, b) => a.t - b.t);
  return ev;
}
function renderAgenda() {
  const ul = $('#agendaList');
  const ev = agendaEvents();
  const rel = (ts) => { const d = Math.round((ts - Date.now() / 1000) / 86400); return d <= 0 ? t("aujourd'hui") : d === 1 ? t('demain') : t('dans {0} j', d); };
  const icon = { earn: '📊', div: '💶', pay: '💰' };
  let month = '';
  let html = ev.slice(0, 30).map((e) => {
    const m = new Date(e.t * 1000).toLocaleDateString(LOC, { month: 'long', year: 'numeric' });
    const head = m !== month ? `<li class="a-section">${esc(m)}</li>` : '';
    month = m;
    return head + `<li class="ag-item ${e.kind}" data-sym="${esc(e.sym)}">
      <div class="ag-date"><b>${new Date(e.t * 1000).toLocaleDateString(LOC, { day: 'numeric', month: 'short' })}</b><span>${esc(rel(e.t))}</span></div>
      <div class="w-txt"><div class="w-sym">${logoHtml(e.sym, 'sm')} ${esc(shortSym(e.sym))}</div><div class="w-name">${icon[e.kind]} ${esc(e.txt)}</div></div></li>`;
  }).join('');
  const divs = agenda.data.filter((c) => c.dividend_rate);
  if (divs.length) {
    html += `<li class="a-section">${esc(t('Dividendes annuels'))}</li>` + divs.map((c) => `<li class="ag-item" data-sym="${esc(c.symbol)}">
      <div class="w-txt"><div class="w-sym">${logoHtml(c.symbol, 'sm')} ${esc(shortSym(c.symbol))}</div></div>
      <div class="right small">${fmt(c.dividend_rate, 2)} ${esc(curSym(c.currency))} ${esc(t('/ an'))}${c.dividend_yield != null ? `<br><span class="up">${esc(t('rendement'))} ${fmt(c.dividend_yield, 2)} %</span>` : ''}</div></li>`).join('');
  }
  ul.innerHTML = html || `<li class="empty">${esc(t('Aucun évènement à venir pour les actions de votre liste.'))}<br>${esc(t('Les cryptos et les indices n\'ont ni résultats ni dividendes.'))}</li>`;
}
$('#agendaList').addEventListener('click', (e) => { const li = e.target.closest('[data-sym]'); if (li) { loadSymbol(li.dataset.sym); if (mobile()) setView('chart'); } });

// ============================================================ tri de la liste
const SORTS = { manual: 'Ordre manuel', chg_desc: 'Variation ↓ (meilleures d\'abord)', chg_asc: 'Variation ↑ (pires d\'abord)', name: 'Nom (A → Z)', price: 'Prix ↓' };
S.sort = store.get('sort', 'manual');
function sortItems(items) {
  if (S.sort === 'manual') return items;
  const q = (w) => S.quotes[w.symbol];
  const k = { chg_desc: (w) => -(q(w)?.change_pct ?? -1e9), chg_asc: (w) => q(w)?.change_pct ?? 1e9, name: (w) => shortSym(w.symbol), price: (w) => -(q(w)?.price ?? 0) }[S.sort];
  return [...items].sort((a, b) => { const x = k(a), y = k(b); return x < y ? -1 : x > y ? 1 : 0; });
}
$('#sortBtn').addEventListener('click', (e) => {
  openMenu(`<div class="ctx-title">⇅ Trier la liste</div>${Object.entries(SORTS).map(([k, l]) => `<button data-act="${k}" class="${S.sort === k ? 'on' : ''}">${l}</button>`).join('')}
    <div class="ctx-label" style="text-transform:none;letter-spacing:0">Le tri s'applique dans chaque groupe. Pour réorganiser à la main, choisissez « Ordre manuel ».</div>`, e.currentTarget, 0, 0, (act) => {
    S.sort = act; store.set('sort', act); closeMenu(); renderWatch();
    $('#sortBtn').classList.toggle('on', act !== 'manual');
  });
});

// ============================================================ plusieurs graphiques
let LAYOUT = store.get('layout', 1);
let MINIS = store.get('minis', []);
let minis = [];   // {el, chart, series, symbol, tf}
let searchTarget = null;
function setLayout(n) {
  LAYOUT = n; store.set('layout', n);
  const eff = mobile() ? 1 : n;
  $('#charts').className = 'l' + eff;
  const need = eff - 1;
  while (MINIS.length < need) {
    const used = new Set([S.symbol, ...MINIS.map((m) => m.symbol)]);
    const next = S.watch.find((w) => !used.has(w.symbol));
    MINIS.push({ symbol: next ? next.symbol : S.symbol, tf: '1d' });
  }
  store.set('minis', MINIS);
  minis.forEach((m) => { m.chart.remove(); m.el.remove(); }); minis = [];
  for (let i = 0; i < need; i++) createMini(i);
  setTimeout(() => { sizeOverlay(); scheduleDraw(); }, 50);
}
function createMini(i) {
  const cfg = MINIS[i];
  const el = document.createElement('div'); el.className = 'mini';
  el.innerHTML = `<div class="mini-head">
      <button class="mini-sym" title="Changer de symbole"></button>
      <span class="mini-q"></span><span class="spacer"></span>
      <select class="mini-tf">${TFS.map(([v, l]) => `<option value="${v}" ${v === cfg.tf ? 'selected' : ''}>${l}</option>`).join('')}</select>
      <button class="mini-main" title="Afficher dans le grand graphique">⤢</button></div>
    <div class="mini-chart"></div>`;
  $('#charts').appendChild(el);
  const ch = LWC.createChart(el.querySelector('.mini-chart'), {
    autoSize: true,
    ...chartOpts(),
    layout: { background: { type: 'solid', color: T.bg }, textColor: T.dim, fontSize: 10, attributionLogo: false },
    timeScale: { borderColor: T.line, timeVisible: true, rightOffset: 4 },
    crosshair: { mode: LWC.CrosshairMode.Normal },
    localization: { locale: LOC },
  });
  const series = ch.addSeries(LWC.CandlestickSeries, { ...candleOpts(), borderVisible: false });
  const m = { el, chart: ch, series, i };
  minis.push(m);
  el.querySelector('.mini-sym').onclick = () => { searchTarget = i; openSearch(); };
  el.querySelector('.mini-tf').onchange = (e) => { MINIS[i].tf = e.target.value; store.set('minis', MINIS); loadMini(m); };
  el.querySelector('.mini-main').onclick = () => {
    const old = S.symbol; const target = MINIS[i].symbol;
    MINIS[i].symbol = old; store.set('minis', MINIS);
    loadSymbol(target); loadMini(m);
  };
  loadMini(m);
}
async function loadMini(m, refresh = false) {
  const cfg = MINIS[m.i]; if (!cfg) return;
  const head = m.el.querySelector('.mini-sym');
  head.innerHTML = `${logoHtml(cfg.symbol, 'sm')} <b>${esc(shortSym(cfg.symbol))}</b> ▾`;
  try {
    const c = await api(`/candles?symbol=${encodeURIComponent(cfg.symbol)}&tf=${cfg.tf}`);
    const bars = c.candles.map((k) => ({ ...k, time: k.time + TZ }));
    const last = bars[bars.length - 1]; const prec = decimalsFor(last ? last.close : 1);
    m.series.applyOptions({ priceFormat: { type: 'price', precision: prec, minMove: 1 / 10 ** prec } });
    m.series.setData(bars);
    if (!refresh) m.chart.timeScale().setVisibleLogicalRange({ from: Math.max(0, bars.length - 120), to: bars.length + 4 });
    const q = S.quotes[cfg.symbol];
    const first = bars[0];
    m.el.querySelector('.mini-q').innerHTML = last ? `${fmt(last.close, prec)} ${esc(curSym(c.currency))}${q ? ` <span class="${q.change_pct >= 0 ? 'up' : 'down'}">${fmtPct(q.change_pct)}</span>` : ''}` : '';
    void first;
  } catch {}
}
$('#layoutBtn').addEventListener('click', (e) => {
  openMenu(`<div class="ctx-title">⊞ Disposition</div>
    <button data-act="1" class="${LAYOUT === 1 ? 'on' : ''}">▣ Un graphique</button>
    <button data-act="2" class="${LAYOUT === 2 ? 'on' : ''}">◫ Deux côte à côte</button>
    <button data-act="3" class="${LAYOUT === 3 ? 'on' : ''}">⊟ Trois (1 grand + 2)</button>
    <button data-act="4" class="${LAYOUT === 4 ? 'on' : ''}">⊞ Quatre</button>
    <div class="ctx-label" style="text-transform:none;letter-spacing:0">Cliquez le nom d'un petit graphique pour changer de symbole, ⤢ pour l'agrandir.</div>`, e.currentTarget, 0, 0, (act) => { closeMenu(); setLayout(+act); });
});
setInterval(() => { if (!document.hidden) minis.forEach((m) => loadMini(m, true)); }, 20000);

// ============================================================ comparaison de courbes
const CMP_COLORS = ['#ff9f43', '#2ec4d6', '#e056fd'];
S.compare = store.get('compare', []);
let cmpSeries = {};   // symbole -> { s, bars, color }
async function loadCompare() {
  Object.values(cmpSeries).forEach((x) => { try { chart.removeSeries(x.s); } catch {} });
  cmpSeries = {};
  const list = S.compare.filter((c) => c !== S.symbol);
  candleSeries.priceScale().applyOptions({ mode: list.length ? LWC.PriceScaleMode.Percentage : LWC.PriceScaleMode.Normal });
  $('#cmpBtn').classList.toggle('on', list.length > 0);
  const sym = S.symbol, tf = S.tf;
  list.forEach((c) => {
    const color = CMP_COLORS[S.compare.indexOf(c) % CMP_COLORS.length];
    const s = chart.addSeries(LWC.LineSeries, { color, lineWidth: 2, priceLineVisible: false, lastValueVisible: true, title: shortSym(c), crosshairMarkerVisible: true }, 0);
    cmpSeries[c] = { s, bars: [], color };
  });
  updateLegend({});
  await Promise.all(list.map(async (c) => {
    try {
      const r = await api(`/candles?symbol=${encodeURIComponent(c)}&tf=${tf}`);
      if (sym !== S.symbol || tf !== S.tf || !cmpSeries[c]) return;
      // ne garder que la période couverte par le graphique principal (plus un peu de marge)
      const from = S.bars.length ? S.bars[0].time : 0;
      const bars = mapBars(r.candles).filter((b) => b.time >= from);
      cmpSeries[c].bars = bars;
      cmpSeries[c].s.setData(bars.map((b) => ({ time: b.time, value: b.close })));
    } catch {}
  }));
  rebuildTimeline(); updateLegend({}); scheduleDraw();
}
function cmpLegend() {
  const list = S.compare.filter((c) => c !== S.symbol);
  if (!list.length) return '';
  return `<div class="cmp-leg"><span class="dim">Comparaison en % :</span> <span class="cmp-chip main">● ${esc(shortSym(S.symbol))}</span>${list.map((c) => {
    const col = CMP_COLORS[S.compare.indexOf(c) % CMP_COLORS.length];
    return `<span class="cmp-chip" style="color:${col}">● ${esc(shortSym(c))}<button data-rmcmp="${esc(c)}" title="Retirer">✕</button></span>`;
  }).join('')}</div>`;
}
$('#legend').addEventListener('click', (e) => {
  const b = e.target.closest('[data-rmcmp]'); if (!b) return;
  S.compare = S.compare.filter((c) => c !== b.dataset.rmcmp); store.set('compare', S.compare); loadCompare();
});
$('#cmpBtn').addEventListener('click', () => {
  if (S.compare.length >= 3) return toast('3 comparaisons maximum : retirez-en une dans la légende du graphique');
  searchTarget = 'compare'; openSearch();
  $('#searchInput').placeholder = 'Comparer avec : bitcoin, NVDA, or, S&P 500…';
});

// ============================================================ actualités
S.newsLang = store.get('news_lang', 'all');
S.newsDay = 0;
let newsData = { at: 0, key: '', days: [], sources: [] };
async function loadNews(force) {
  const key = S.newsLang;
  if (!force && newsData.key === key && Date.now() - newsData.at < 600e3) return;
  const q = `/news?days=7&tz=${-new Date().getTimezoneOffset()}` + (S.newsLang === 'all' ? '' : `&lang=${S.newsLang}`);
  try { const r = await api(q); newsData = { at: Date.now(), key, days: r.days, sources: r.sources }; } catch { newsData.days = []; }
}
function dayLabel(iso, i) {
  if (i === 0 && iso === new Date(Date.now() - new Date().getTimezoneOffset() * 60e3).toISOString().slice(0, 10)) return t("Aujourd'hui");
  const d = new Date(iso + 'T12:00:00');
  const y = new Date(); y.setDate(y.getDate() - 1);
  if (d.toDateString() === y.toDateString()) return t('Hier');
  return d.toLocaleDateString(LOC, { weekday: 'short', day: 'numeric', month: 'short' });
}
function newsHtml() {
  const days = newsData.days;
  const langSel = `<div class="seg small-seg" id="newsLang">
      <button data-nl="all" class="${S.newsLang === 'all' ? 'active' : ''}">${esc(t('Toutes les langues'))}</button>
      <button data-nl="${LANG}" class="${S.newsLang === LANG ? 'active' : ''}">${esc(t('Ma langue'))}</button></div>`;
  if (!days.length) {
    return `<div class="n-head">${langSel}</div><div class="h-box"><div class="h-empty">${esc(t("Pas encore d'actualités : le serveur lit les sources toutes les 30 minutes."))}${S.newsLang !== 'all' ? ' ' + esc(t('Essayez « Toutes les langues ».')) : ''}</div></div>`;
  }
  const di = Math.min(S.newsDay, days.length - 1);
  const day = days[di];
  const chips = days.map((d, i) => `<button data-nd="${i}" class="${i === di ? 'active' : ''}">${esc(dayLabel(d.date, i))}</button>`).join('');
  const top = day.stories.slice(0, 3);
  const brief = `<div class="n-brief"><b>${esc(t('En bref'))}</b> · ${esc(t('{0} articles lus, les sujets les plus repris :', day.count))}<ul>${top.map((s) => `<li>${esc(s.title)}</li>`).join('')}</ul></div>`;
  const items = day.stories.map((s) => `<article class="n-item">
      <div class="n-meta">${new Date(s.ts * 1000).toLocaleTimeString(LOC, { hour: '2-digit', minute: '2-digit' })} · ${s.sources.map(([n, l]) => `<a href="${esc(l)}" target="_blank" rel="noopener noreferrer" class="n-src ${s.kind}">${esc(n)}</a>`).join('')}${s.sources.length > 1 ? `<span class="n-multi">${esc(t('{0} sources', s.sources.length))}</span>` : ''}</div>
      <a class="n-title" href="${esc(s.link)}" target="_blank" rel="noopener noreferrer">${esc(s.title)}</a>
      ${s.desc ? `<p class="n-desc">${esc(s.desc)}</p>` : ''}
      ${s.symbols.length ? `<div class="n-tags">${s.symbols.map((x) => `<button data-sym="${esc(x)}">${logoHtml(x, 'sm')} ${esc(shortSym(x))}</button>`).join('')}</div>` : ''}
    </article>`).join('');
  const ok = newsData.sources.filter((x) => x.ok).length;
  const off = newsData.sources.filter((x) => !x.ok && x.error);
  return `<div class="n-head"><div class="seg small-seg n-days">${chips}</div>${langSel}</div>
    ${brief}<div class="h-box n-list">${items}</div>
    <p class="small dim">${esc(t('Sources : {0} sur {1} accessibles', ok, newsData.sources.length))} (${newsData.sources.map((x) => esc(x.name) + (x.ok ? '' : ' ✕')).join(', ')})${off.length ? '' : ''}. ${esc(t('Sélection automatique : un sujet repris par plusieurs sources passe devant. Aucun texte n\'est réécrit.'))}</p>`;
}

// ============================================================ accueil (vue d'ensemble)
const sparks = {};   // symbole -> { at, vals }
// page affichée gardée dans l'adresse : un rechargement revient au même endroit
const PAGE_SLUG = { virt: 'virtuel', senti: 'sentiment', market: 'marche', port: 'portefeuille', alarms: 'alarmes', agenda: 'agenda', plats: 'plateformes', guide: 'guide' };
function saveRoute() {
  let h = '';
  if (!$('#home').hidden) h = 'accueil' + (S.homePage ? '/' + PAGE_SLUG[S.homePage] + (S.homePage === 'market' && S.marketFilter !== 'all' ? '-' + S.marketFilter : '') : '');
  else { const v = (document.body.className.match(/view-(watch|alarms|port|notes|agenda)/) || [])[1]; if (v && mobile()) h = 'vue/' + v; }
  // chaque changement de page devient une étape de l'historique : le bouton « retour » du navigateur ou du téléphone y revient
  const url = location.pathname + (h ? '#' + h : '');
  try {
    if (S.routing || url === location.pathname + location.hash) history.replaceState(null, '', url);
    else history.pushState(null, '', url);
  } catch {}
  updateTitle();
}
function applyRoute() {
  S.routing = true;
  try {
    const d = document.querySelector('dialog[open]'); if (d) { d._snap = null; d.close(); }
    closeMenu();
    const h = decodeURIComponent(location.hash.slice(1));
    if (h.startsWith('accueil')) { restoreRoute(); if (!h.includes('/') && S.homePage) openDetail(null); }
    else if (h.startsWith('vue/') && mobile()) restoreRoute();
    else { if (!$('#home').hidden) showHome(false); if (mobile()) setView('chart'); }
  } finally { S.routing = false; }
}
window.addEventListener('popstate', applyRoute);
// mode discret : montants et quantités floutés (pour montrer l'écran sans dévoiler son patrimoine) ; gardé sur cet appareil
$('#privBtn').addEventListener('click', () => {
  setPrivacy(!S.privacy);
  const loc = { localization: { locale: LOC, priceFormatter: (v) => (S.privacy ? '•••' : money(v, 0)) } };
  try { phChart?.applyOptions(loc); } catch {} try { hpChart?.applyOptions(loc); } catch {}
  renderPortfolio(); renderPortHistory?.(); S.platsFull = true; renderHome(); if (S.homePage === 'port') drawPortDetailChart?.();
  toast(t(S.privacy ? 'Mode discret : montants masqués' : 'Montants affichés'));
});
setPrivacy(store.get('privacy', false));
function restoreRoute() {
  const h = decodeURIComponent(location.hash.slice(1));
  if (h.startsWith('accueil')) {
    showHome(true);
    const sub = h.split('/')[1];
    if (sub) {
      const [slug, filt] = sub.split('-');
      const page = Object.keys(PAGE_SLUG).find((k) => PAGE_SLUG[k] === slug);
      if (page) openDetail(page === 'market' ? 'market:' + (filt || 'all') : page);
    }
  } else if (h.startsWith('vue/') && mobile()) setView(h.slice(4));
}
function showHome(on = true) {
  if (!on) S.homePage = null;
  $('#home').hidden = !on;
  if (on) { closeMenu(); document.body.classList.remove('view-watch', 'view-alarms', 'view-port', 'view-notes', 'view-agenda'); renderHome(); loadHomeData(); }
  else scheduleDraw();
  saveRoute();
}
function sparkSvg(vals) {
  if (!vals || vals.length < 2) return '<svg class="spark"></svg>';
  const mn = Math.min(...vals), mx = Math.max(...vals), w = 120, h = 36;
  const pts = vals.map((v, i) => `${(i / (vals.length - 1) * w).toFixed(1)},${(h - 2 - (v - mn) / ((mx - mn) || 1) * (h - 4)).toFixed(1)}`).join(' ');
  return `<svg class="spark" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none"><polyline points="${pts}" fill="none" stroke="var(--${vals[vals.length - 1] >= vals[0] ? 'up' : 'down'})" stroke-width="1.6" vector-effect="non-scaling-stroke"/></svg>`;
}
function homeFavs() { const f = S.watch.filter((w) => w.fav); return byOrder(f.length ? f : S.watch, 'fav', (w) => w.symbol).slice(0, 8); }
// ordre des bulles de l'accueil choisi par l'utilisateur (gardé sur cet appareil) ; les nouvelles arrivent à la fin
function byOrder(list, zone, key) {
  let ord = store.get('home_order_' + zone, []);
  if (ord.includes('market:up') || ord.includes('market:down')) {   // anciennes bulles hausses/baisses → bulle Marché
    ord = ord.map((k) => (k === 'market:up' ? 'market' : k)).filter((k) => k !== 'market:down' && k !== 'market:up');
    store.set('home_order_' + zone, ord);
  }
  const pos = (x) => { const i = ord.indexOf(key(x)); return i < 0 ? 1e6 : i; };
  return list.map((x, i) => [x, i]).sort((a, b) => pos(a[0]) - pos(b[0]) || a[1] - b[1]).map((a) => a[0]);
}
S.homePage = null;
// ---------- bulle « Marché » : hausses / baisses, chaque onglet avec sa source (Suivis, Crypto, Actions, Tout)
S.movers = null;
const mktDir = () => store.get('mkt_dir', 'up');
const movSrc = (dir = mktDir()) => store.get('mov_src_' + dir, 'watch');
async function loadMovers() { try { S.movers = await api('/movers'); } catch {} if (!$('#home').hidden && !S.homeDrag) renderHome(); }
const MOV_SRC = [['watch', 'Suivis'], ['crypto', 'Crypto'], ['stocks', 'Actions'], ['all', 'Tout']];
function movSeg(dir) {
  const cur = movSrc(dir);
  return `<div class="mov-seg" role="tablist">${MOV_SRC.map(([k, l]) => `<button type="button" role="tab" aria-selected="${k === cur}" class="${k === cur ? 'active' : ''}" data-hact="mov-src" data-v="${dir}:${k}">${esc(t(l))}</button>`).join('')}</div>`;
}
// liste classée pour une direction et une source ; null = pas encore chargé, false = indisponible
function movList(dir, src) {
  if (src === 'watch') {
    const q = S.watch.filter((w) => S.quotes[w.symbol]).map((w) => ({ symbol: w.symbol, name: w.name, price: S.quotes[w.symbol].price, change_pct: S.quotes[w.symbol].change_pct, currency: S.quotes[w.symbol].currency }));
    return q.filter((m) => (dir === 'up' ? m.change_pct > 0 : m.change_pct < 0)).sort((a, b) => (dir === 'up' ? b.change_pct - a.change_pct : a.change_pct - b.change_pct));
  }
  if (!S.movers) return null;
  const pick = (k) => S.movers[k]?.[dir];
  if (src !== 'all') return pick(src) || false;
  const a = [...(pick('crypto') || []), ...(pick('stocks') || [])];
  if (!pick('crypto') && !pick('stocks')) return false;
  return a.sort((x, y) => (dir === 'up' ? y.change_pct - x.change_pct : x.change_pct - y.change_pct));
}
const inWatch = (sym) => S.watch.some((w) => w.symbol === sym);
function movRowsHtml(list, n, plus) {
  return list.slice(0, n).map((m) => `<div class="h-row mov-row" data-sym="${esc(m.symbol)}" role="button" tabindex="0" title="${esc(m.name)}"><div class="w-sym">${logoHtml(m.symbol, 'sm')} ${esc(shortSym(m.symbol))}</div><div>${fmtShort(m.price)} &nbsp;<b class="${m.change_pct >= 0 ? 'up' : 'down'}">${fmtPct(m.change_pct)}</b>${plus ? (inWatch(m.symbol) ? `<span class="mov-in" title="${esc(t('Déjà dans votre liste'))}">✓</span>` : `<button type="button" class="mov-add" data-hact="mov-add" data-v="${esc(m.symbol)}" data-n="${esc(m.name)}" title="${esc(t('Ajouter à ma liste'))}" aria-label="${esc(t('Ajouter à ma liste'))}">＋</button>`) : ''}</div></div>`).join('');
}
function marketBox() {
  const dir = mktDir(), src = movSrc(dir), list = movList(dir, src);
  const tabs = `<div class="mkt-tabs">${[['up', 'Hausses'], ['down', 'Baisses']].map(([k, l]) => `<button type="button" class="${k === dir ? 'active ' + (k === 'up' ? 'up' : 'down') : ''}" data-hact="mkt-dir" data-v="${k}">${k === 'up' ? '▲' : '▼'} ${esc(t(l))}</button>`).join('')}</div>`;
  let body;
  if (list === null) body = `<div class="h-empty">${esc(t('Chargement…'))}</div>`;
  else if (list === false) body = `<div class="h-empty">${esc(t('Classement indisponible pour le moment.'))}</div>`;
  else body = movRowsHtml(list, 4, src !== 'watch') || `<div class="h-empty">${esc(t(dir === 'up' ? 'Aucune hausse pour le moment.' : 'Aucune baisse pour le moment.'))}</div>`;
  return tabs + movSeg(dir) + body;
}
async function addToWatchFrom(sym, name) {
  if (inWatch(sym)) return;
  S.watch.push({ symbol: sym, name: name || shortSym(sym), group: '', flag: '', fav: false }); saveWatch(); renderWatch();
  toast(esc(t('{0} ajouté à votre liste', shortSym(sym)))); refreshQuotes(); renderHome();
}

// ---------- portefeuilles virtuels : argent fictif pour s'entraîner, ou idées « si j'avais acheté »
S.virt = []; S.virtSel = store.get('virt_sel', null);
const virtSyms = () => [...new Set([...(S.virt || []).flatMap((p) => p.trades.map((x) => x.symbol)), ...Object.values(S.vw || {}).flatMap((w) => w.syms || [])])];
const isWatchPf = (pf) => !!(pf && pf.addrs && pf.addrs.length);
async function loadVirt() { try { S.virt = (await api('/virtuals')) || []; } catch {} }
async function saveVirt() { try { S.virt = await api('/virtuals', { method: 'PUT', body: S.virt }); } catch (x) { toast(t(x.message), 'err'); } }
const todayStr = () => new Date().toISOString().slice(0, 10);
function virtCalc(pf) {   // positions (coût moyen), argent restant, gains réalisés et latents, en euros
  const hold = {}; let cash = pf.cash ?? 0, realized = 0, spent = 0;
  const tr = [...pf.trades].sort((a, b) => (a.date + a.id).localeCompare(b.date + b.id));
  for (const x of tr) {
    const h = hold[x.symbol] = hold[x.symbol] || { symbol: x.symbol, name: x.name, qty: 0, cost: 0, cur: x.cur };
    if (x.kind === 'buy') { h.qty += x.qty; h.cost += x.eur + x.fee; cash -= x.eur + x.fee; spent += x.eur + x.fee; }
    else {   // seule la quantité réellement détenue est vendue (et créditée)
      const q = Math.min(x.qty, h.qty), part = h.qty ? h.cost * q / h.qty : 0, got = x.qty ? (x.eur - x.fee) * q / x.qty : 0;
      realized += got - part; h.qty -= q; h.cost -= part; cash += got;
    }
  }
  const rows = Object.values(hold).filter((h) => h.qty > 1e-12).map((h) => {
    const q = S.quotes[h.symbol], v = q ? toEur(h.qty * q.price, q.currency) : null;
    return { ...h, q, v, gain: v != null ? v - h.cost : null, avg: h.qty ? h.cost / h.qty : 0 };
  });
  const value = rows.reduce((s, r) => s + (r.v ?? r.cost), 0), cost = rows.reduce((s, r) => s + r.cost, 0);
  const latent = value - cost, gain = realized + latent;
  const base = pf.cash != null ? pf.cash : spent;   // idées : rapporté à ce qui a été « investi »
  return { rows, cash: pf.cash != null ? cash : null, value, total: (pf.cash != null ? cash : 0) + value, gain, pct: base ? gain / base * 100 : 0, realized, spent };
}
// ---------- portefeuille d'une autre personne : adresses publiques lues en lecture seule
const VW_PRESETS = [
  { name: 'Satoshi Nakamoto', note: 'Bitcoin · adresse du bloc genèse', addr: '1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa' },
  { name: 'Vitalik Buterin', note: 'Ethereum · vitalik.eth', addr: '0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045' },
  { name: 'Ethereum Foundation', note: 'Ethereum · portefeuille historique', addr: '0xde0B295669a9FD93d5F28D9Ec85E40f4cb697BAe' },
];
S.vw = {};   // id -> { at, loading, items, errors, syms }
const VW_TTL = 10 * 60 * 1000;
async function loadVw(pf, force = false) {
  const cur = S.vw[pf.id];
  if (cur && (cur.loading || (!force && Date.now() - cur.at < VW_TTL && cur.key === pf.addrs.join('|')))) return;
  const w = S.vw[pf.id] = { ...(cur || {}), loading: true, key: pf.addrs.join('|') };
  if (S.homePage === 'virt') renderHome();
  const items = [], errors = [];
  await Promise.all(pf.addrs.map(async (address) => {
    try { const r = await api('/wallets/explore', { method: 'POST', body: { address } }); r.items.forEach((it) => items.push({ ...it, address })); (r.errors || []).forEach((e) => errors.push({ ...e, address })); }
    catch (x) { errors.push({ address, error: x.message }); }
  }));
  const tickers = items.filter((it) => it.asset && it.balance > 0).map((it) => it.ticker);
  await refreshQuotesFor(tickers);
  const syms = (await Promise.all([...new Set(tickers)].map(exFindSym))).filter(Boolean).map((r) => r.symbol);
  Object.assign(w, { at: Date.now(), loading: false, items, errors, syms });
  renderHome();
}
function watchCalc(pf) {   // avoirs groupés par jeton, valeur en euros et variation du jour
  const w = S.vw[pf.id];
  if (!w || !w.items) return { rows: [], total: 0, day: 0, dayPct: 0, loading: !!w?.loading, errors: [] };
  const by = {};
  for (const it of w.items) {
    if (!(it.balance > 0)) continue;
    const k = it.asset ? it.ticker : it.label + '|' + it.chain;
    const r = by[k] = by[k] || { ticker: it.ticker, label: it.label, chains: new Set(), qty: 0, asset: !!it.asset };
    r.qty += it.balance; r.chains.add(CHAIN_NAME[it.chain] || it.chain);
  }
  let total = 0, day = 0;
  const rows = Object.values(by).map((r) => {
    const sym = r.asset ? (exKnownSym(r.ticker) || exSymCache[r.ticker]?.symbol) : null, q = sym && S.quotes[sym];
    const v = q && isFinite(q.price) ? toEur(r.qty * q.price, q.currency) : null;
    if (v != null) { total += v; if (isFinite(q.change_pct)) day += v - v / (1 + q.change_pct / 100); }
    return { ...r, sym, q, v };
  }).sort((a, b) => (b.v ?? -1) - (a.v ?? -1));
  return { rows, total, day, dayPct: total - day ? day / (total - day) * 100 : 0, loading: w.loading, errors: w.errors || [] };
}
function renderWatchPf(pf) {
  loadVw(pf);
  const c = watchCalc(pf), w = S.vw[pf.id];
  const stats = `<div class="hd-stats">
      <div><span>${esc(t('Valeur connue'))}</span><b>${w?.items ? esc(money(c.total, 2)) : '…'}</b></div>
      <div><span>${esc(t("Aujourd'hui"))}</span><b class="${c.day >= 0 ? 'up' : 'down'}">${w?.items ? `${esc(moneySigned(c.day))} (${fmtPct(c.dayPct)})` : '…'}</b></div>
      <div><span>${esc(t('Mis à jour'))}</span><b>${c.loading ? esc(t('lecture…')) : w?.at ? esc(new Date(w.at).toLocaleTimeString(LOC, { hour: '2-digit', minute: '2-digit' })) : '…'}</b></div>
    </div>`;
  const addrs = `<div class="vw-addrs">${pf.addrs.map((a) => `<span class="vw-addr mono" title="${esc(a)}">${esc(shortAddr(a))}<button class="btn tiny" data-hact="vw-copy" data-v="${esc(a)}" title="${esc(t('Copier'))}" aria-label="${esc(t('Copier'))}">⧉</button>${pf.addrs.length > 1 ? `<button class="btn tiny" data-hact="vw-rmaddr" data-v="${esc(a)}" title="${esc(t('Retirer'))}" aria-label="${esc(t('Retirer'))}">✕</button>` : ''}</span>`).join('')}</div>`;
  const tools = `<div class="v-tools"><button class="btn" data-hact="vw-refresh" ${c.loading ? 'disabled' : ''}>${esc(t('Actualiser'))}</button><button class="btn" data-hact="vw-addaddr">＋ ${esc(t('Ajouter une adresse'))}</button>
      <span class="v-sp"></span><button class="btn tiny" data-hact="v-rename">${esc(t('Renommer'))}</button><button class="btn tiny" data-hact="v-del">${esc(t('Supprimer'))}</button></div>`;
  const table = `<div class="h-box hd-table v-table v-watch">
      <div class="hd-row hd-th"><span>${esc(t('Actif'))}</span><span>${esc(t('Quantité'))}</span><span class="m-hide">${esc(t('Cours'))}</span><span>${esc(t('Valeur'))}</span><span class="m-hide">${esc(t('Jour'))}</span></div>
      ${c.rows.map((r) => `<div class="hd-row" ${r.sym ? `data-sym="${esc(r.sym)}" role="button" tabindex="0"` : ''}>
        <span class="w-sym">${logoHtml(r.sym || 'BINANCE:' + r.ticker + 'EUR')}<span class="hd-n"><b>${esc(r.asset ? r.ticker : t(r.label))}</b><small>${esc([...r.chains].join(', '))}</small></span></span>
        <span class="mono">${esc(qtyTxt(r.qty))}</span>
        <span class="mono m-hide">${r.q ? esc(fmt(r.q.price)) + ' ' + esc(r.q.currency || '') : '—'}</span>
        <span class="mono">${r.v != null ? esc(money(r.v, 2)) : '—'}</span>
        <span class="mono m-hide ${r.q && r.q.change_pct >= 0 ? 'up' : 'down'}">${r.q ? fmtPct(r.q.change_pct) : ''}</span></div>`).join('')}
      ${c.rows.length ? '' : `<div class="h-empty">${esc(t(c.loading || !w?.items ? 'Lecture des adresses…' : 'Aucun avoir trouvé sur ces adresses.'))}</div>`}
    </div>`;
  const errs = c.errors.length ? `<p class="small down">⚠ ${c.errors.map((e) => esc(`${shortAddr(e.address)} · ${CHAIN_NAME[e.chain] || e.chain || ''} : ${t(e.error)}`)).join('<br>')}</p>` : '';
  return stats + addrs + tools + table + errs + `<p class="small dim v-foot">${esc(t('Lecture seule des adresses publiques, mise à jour toutes les 10 minutes. Une personne peut avoir d\'autres adresses que celles-ci : la valeur affichée n\'est donc qu\'une partie de ce qu\'elle possède.'))}</p>`;
}
// rejoue toutes les opérations dans l'ordre des dates avec la nouvelle : à aucun moment on ne vend plus
// que ce qu'on détenait, ni on ne dépense plus que l'argent fictif disponible à cette date
function virtCheck(pf, nt) {
  const all = [...pf.trades, nt].sort((a, b) => (a.date + a.id).localeCompare(b.date + b.id));
  const held = {}; let cash = pf.cash ?? Infinity;
  const day = (d) => new Date(d + 'T12:00').toLocaleDateString(LOC, { day: 'numeric', month: 'short', year: 'numeric' });
  for (const x of all) {
    const h = held[x.symbol] || 0;
    if (x.kind === 'buy') {
      cash -= x.eur + x.fee;
      if (cash < -1e-6) return x === nt ? t('Pas assez d\'argent fictif le {0} : il restait {1}.', day(x.date), money(cash + x.eur + x.fee, 2)) : t('Impossible : l\'achat du {0} n\'aurait plus assez d\'argent fictif.', day(x.date));
      held[x.symbol] = h + x.qty;
    } else {
      if (x.qty > h * (1 + 1e-9) + 1e-12) return x === nt ? t('Le {0}, vous n\'en déteniez que {1}.', day(x.date), qtyTxt(h)) : t('Impossible : la vente du {0} porterait sur plus que ce qui serait détenu.', day(x.date));
      held[x.symbol] = h - x.qty; cash += x.eur - x.fee;
    }
  }
  return null;
}
function virtBox() {
  if (!S.virt.length) return `<div class="h-empty">${esc(t('Entraînez-vous avec de l\'argent fictif, notez « si j\'avais acheté… », ou suivez l\'adresse d\'une autre personne.'))}<br><button class="btn tiny primary" data-hact="v-new" style="margin-top:8px">＋ ${esc(t('Créer'))}</button></div>`;
  return S.virt.slice(0, 4).map((pf) => {
    if (isWatchPf(pf)) { loadVw(pf); const c = watchCalc(pf), ok = !!S.vw[pf.id]?.items;
      return `<div class="h-row" data-hact="v-open" data-v="${esc(pf.id)}" role="button" tabindex="0"><span class="w-sym"><b>${esc(pf.name)}</b> <small class="dim">◎</small></span><span class="mono">${ok ? esc(money(c.total, 0)) : '…'}</span><span class="${c.day >= 0 ? 'up' : 'down'} mono">${ok ? fmtPct(c.dayPct) : ''}</span></div>`; }
    const c = virtCalc(pf);
    return `<div class="h-row" data-hact="v-open" data-v="${esc(pf.id)}" role="button" tabindex="0"><span class="w-sym"><b>${esc(pf.name)}</b></span><span class="mono pv">${esc(money(c.total, 0))}</span><span class="${c.gain >= 0 ? 'up' : 'down'} mono">${fmtPct(c.pct)}</span></div>`; }).join('');
}
function renderVirt(wrap, none) {
  const acts = `<div class="hd-acts"><button class="btn" data-hact="v-new">＋ ${esc(t('Nouveau portefeuille'))}</button></div>`;
  const head = detailHead(t('Portefeuilles virtuels'), esc(t('Argent fictif, idées et adresses suivies : rien ne touche à votre vrai portefeuille.')), acts);
  if (!S.virt.length) {
    wrap(head + `<div class="h-box v-empty"><p>${esc(t('Deux façons de vous en servir :'))}</p>
      <ul><li><b>${esc(t('S\'entraîner'))}</b> : ${esc(t('partez avec une somme fictive (10 000 € par exemple), achetez et vendez au cours réel, et voyez ce que vous auriez gagné ou perdu.'))}</li>
      <li><b>${esc(t('Suivre une idée'))}</b> : ${esc(t('notez « si j\'avais acheté telle crypto à telle date » : NidPie retrouve le cours de ce jour-là et suit l\'évolution.'))}</li>
      <li><b>${esc(t('Suivre une autre personne'))}</b> : ${esc(t('collez une adresse publique (Satoshi, Vitalik…) et voyez ce qu\'elle contient, en lecture seule.'))}</li></ul>
      <button class="btn primary" data-hact="v-new">＋ ${esc(t('Créer mon premier portefeuille virtuel'))}</button></div>`);
    return;
  }
  const pf = S.virt.find((p) => p.id === S.virtSel) || S.virt[0]; S.virtSel = pf.id;
  const tabs = `<div class="seg v-tabs">${S.virt.map((p) => `<button data-hact="v-open" data-v="${esc(p.id)}" class="${p.id === pf.id ? 'active' : ''}">${esc(p.name)}</button>`).join('')}</div>`;
  if (isWatchPf(pf)) return wrap(head + tabs + renderWatchPf(pf));
  const c = virtCalc(pf);
  const stats = `<div class="hd-stats">
      <div><span>${esc(t('Valeur totale'))}</span><b class="pv">${esc(money(c.total, 2))}</b></div>
      ${c.cash != null ? `<div><span>${esc(t('Argent fictif restant'))}</span><b class="pv">${esc(money(c.cash, 2))}</b></div>` : `<div><span>${esc(t('« Investi »'))}</span><b class="pv">${esc(money(c.spent, 2))}</b></div>`}
      <div><span>${esc(t('Gain'))}</span><b class="${c.gain >= 0 ? 'up' : 'down'} pv">${esc(moneySigned(c.gain))} (${fmtPct(c.pct)})</b></div>
      <div><span>${esc(t('Départ'))}</span><b>${pf.cash != null ? esc(money(pf.cash, 0)) : esc(t('Idées, sans limite'))}</b></div>
    </div>`;
  const tools = `<div class="v-tools"><button class="btn primary" data-hact="v-buy">＋ ${esc(t('Acheter'))}</button><button class="btn" data-hact="v-idea">${esc(t('Si j\'avais acheté…'))}</button>
      <span class="v-sp"></span><button class="btn tiny" data-hact="v-rename">${esc(t('Renommer'))}</button><button class="btn tiny" data-hact="v-reset">${esc(t('Tout recommencer'))}</button><button class="btn tiny" data-hact="v-del">${esc(t('Supprimer'))}</button></div>`;
  const table = `<div class="h-box hd-table v-table">
      <div class="hd-row hd-th"><span>${esc(t('Symbole'))}</span><span class="m-hide">${esc(t('Quantité'))}</span><span class="m-hide">${esc(t('Prix moyen'))}</span><span class="m-hide">${esc(t('Cours'))}</span><span>${esc(t('Valeur'))}</span><span>${esc(t('Gain'))}</span><span class="hd-actcell"></span></div>
      ${c.rows.map((r) => `<div class="hd-row" data-sym="${esc(r.symbol)}" role="button" tabindex="0">
        <span class="w-sym">${logoHtml(r.symbol)}<span class="hd-n"><b>${esc(shortSym(r.symbol))}</b>${r.name ? `<small>${esc(r.name)}</small>` : ''}</span></span>
        <span class="mono m-hide pv">${esc(qtyTxt(r.qty))}</span><span class="mono m-hide pv">${esc(money(r.avg, 2))}</span>
        <span class="mono m-hide">${r.q ? esc(fmt(r.q.price)) + ' ' + esc(r.q.currency || '') : '…'}</span>
        <span class="mono pv">${r.v != null ? esc(money(r.v, 2)) : '…'}</span>
        <span class="mono ${r.gain >= 0 ? 'up' : 'down'} pv">${r.gain != null ? esc(moneySigned(r.gain)) + `<small> ${fmtPct(r.cost ? r.gain / r.cost * 100 : 0)}</small>` : ''}</span>
        <span class="hd-actcell"><button class="btn tiny" data-hact="v-sell" data-v="${esc(r.symbol)}" title="${esc(t('Vendre'))}">${esc(t('Vendre'))}</button></span></div>`).join('')}
      ${c.rows.length ? '' : `<div class="h-empty">${esc(t('Rien pour l\'instant : cliquez sur « Acheter » ou « Si j\'avais acheté… ».'))}</div>`}
    </div>`;
  const hist = [...pf.trades].sort((a, b) => (b.date + b.id).localeCompare(a.date + a.id));
  const histHtml = hist.length ? `<div class="h-sec">${esc(t('Historique'))}</div><div class="h-box v-hist">${hist.map((x) => `<div class="v-tr">
      <span class="dim small">${esc(new Date(x.date + 'T12:00').toLocaleDateString(LOC, { day: 'numeric', month: 'short', year: '2-digit' }))}</span>
      <span class="${x.kind === 'buy' ? 'up' : 'down'}">${esc(t(x.kind === 'buy' ? 'Achat' : 'Vente'))}</span>
      <span><b>${esc(shortSym(x.symbol))}</b> <span class="mono pv">${esc(qtyTxt(x.qty))}</span> <span class="dim">× ${esc(fmt(x.price))} ${esc(x.cur)}</span>${x.note ? ` <small class="dim">· ${esc(x.note)}</small>` : ''}</span>
      <span class="mono pv">${esc(money(x.eur, 2))}</span>
      <button class="btn tiny" data-hact="v-deltr" data-v="${esc(x.id)}" title="${esc(t('Supprimer'))}">✕</button></div>`).join('')}</div>` : '';
  wrap(head + tabs + stats + tools + table + histHtml + `<p class="small dim v-foot">${esc(t('Cours en direct ; pour une date passée, le cours de clôture de ce jour-là. Conversion en euros au taux actuel.'))}</p>`);
}
async function virtAction(a, v) {
  const pf = S.virt.find((p) => p.id === S.virtSel);
  if (a === 'v-open') { S.virtSel = v; store.set('virt_sel', v); if (S.homePage !== 'virt') return openDetail('virt'); return renderHome(); }
  if (a === 'v-new') return openVNew();
  if (!pf) return;
  if (a === 'vw-refresh') return loadVw(pf, true);
  if (a === 'vw-copy') { try { await navigator.clipboard.writeText(v); toast(t('Adresse copiée')); } catch {} return; }
  if (a === 'vw-addaddr') {
    if (pf.addrs.length >= 10) { toast(t('10 adresses au maximum'), 'err'); return; }
    const n = (prompt(t('Adresse publique à ajouter :')) || '').trim(); if (!n) return;
    if (pf.addrs.includes(n)) { toast(t('Cette adresse est déjà suivie')); return; }
    const before = pf.addrs.length; pf.addrs = [...pf.addrs, n]; await saveVirt();
    const now = S.virt.find((p) => p.id === pf.id);
    if (!now || now.addrs.length === before) { toast(t('Adresse non reconnue'), 'err'); return renderHome(); }
    return loadVw(now, true);
  }
  if (a === 'vw-rmaddr') { pf.addrs = pf.addrs.filter((x) => x !== v); await saveVirt(); const now = S.virt.find((p) => p.id === pf.id); return now ? loadVw(now, true) : renderHome(); }
  if (a === 'v-buy') return openVTrade('buy');
  if (a === 'v-idea') return openVTrade('buy', null, true);
  if (a === 'v-sell') return openVTrade('sell', v);
  if (a === 'v-rename') { const n = prompt(t('Nouveau nom :'), pf.name); if (n && n.trim()) { pf.name = n.trim().slice(0, 40); await saveVirt(); renderHome(); } return; }
  const before = JSON.parse(JSON.stringify(S.virt));
  const undo = (msg) => undoable(esc(msg), async () => { S.virt = before; await saveVirt(); renderHome(); });
  if (a === 'v-reset') { pf.trades = []; await saveVirt(); renderHome(); return undo(t('« {0} » remis à zéro', pf.name)); }
  if (a === 'v-del') { S.virt = S.virt.filter((p) => p !== pf); S.virtSel = S.virt[0]?.id || null; await saveVirt(); renderHome(); return undo(t('« {0} » supprimé', pf.name)); }
  if (a === 'v-deltr') { pf.trades = pf.trades.filter((x) => x.id !== v); await saveVirt(); renderHome(); return undo(t('Opération supprimée')); }
}
// nouveau portefeuille
function openVNew() {
  $('#vnName').value = S.virt.length ? '' : t('Entraînement'); $('#vnCash').value = '10000';
  $('#vnForm').querySelector('input[value="cash"]').checked = true; $('#vnAddr').value = ''; $('#vnErr').textContent = '';
  $('#vnPresets').innerHTML = VW_PRESETS.map((p, i) => `<button type="button" data-vwp="${i}"><b>${esc(p.name)}</b><small>${esc(t(p.note))}</small></button>`).join('');
  vnType();
  $('#vnDlg').showModal(); $('#vnName').focus();
}
function vnType() {
  const ty = $('#vnForm').querySelector('input[name="vnType"]:checked').value;
  $('#vnCashRow').hidden = ty !== 'cash'; $('#vnAddrRow').hidden = ty !== 'watch';
}
$('#vnForm').addEventListener('change', vnType);
$('#vnPresets').addEventListener('click', (e) => {
  const b = e.target.closest('[data-vwp]'); if (!b) return;
  const p = VW_PRESETS[+b.dataset.vwp]; if (!p) return;
  $('#vnAddr').value = p.addr; $('#vnName').value = p.name; $('#vnErr').textContent = '';
  $$('#vnPresets button').forEach((x) => x.classList.toggle('active', x === b));
});
$('#vnForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  if (S.virt.length >= 20) { toast(t('20 portefeuilles virtuels au maximum'), 'err'); return; }
  const ty = $('#vnForm').querySelector('input[name="vnType"]:checked').value;
  if (ty === 'watch') {
    const addr = $('#vnAddr').value.trim();
    if (!addr) { $('#vnErr').textContent = t('Collez une adresse.'); $('#vnAddr').focus(); return; }
    const id = uid().replace(/[^a-z0-9]/gi, '');
    S.virt.push({ id, name: $('#vnName').value.trim() || t('Adresse suivie'), cash: null, created: todayStr(), trades: [], addrs: [addr] });
    await saveVirt();
    if (!isWatchPf(S.virt.find((p) => p.id === id))) {   // le serveur a refusé l'adresse
      S.virt = S.virt.filter((p) => p.id !== id); await saveVirt();
      $('#vnErr').textContent = t('Adresse non reconnue. Réseaux pris en charge : Bitcoin, Ethereum et compatibles, Solana, NEAR, Polkadot, Bittensor, et d\'autres.'); return;
    }
    S.virtSel = id; store.set('virt_sel', id); $('#vnDlg').close();
    if (S.homePage !== 'virt' || $('#home').hidden) { showHome(true); openDetail('virt'); } else renderHome();
    return;
  }
  const idea = ty !== 'cash';
  const cash = parseFloat(String($('#vnCash').value).replace(',', '.').replace(/\s/g, ''));
  if (!idea && !(cash > 0)) { $('#vnCash').focus(); return; }
  const id = uid().replace(/[^a-z0-9]/gi, '');
  S.virt.push({ id, name: $('#vnName').value.trim() || t(idea ? 'Mes idées' : 'Entraînement'), cash: idea ? null : cash, created: todayStr(), trades: [] });
  S.virtSel = id; store.set('virt_sel', id);
  await saveVirt(); $('#vnDlg').close();
  if (S.homePage !== 'virt' || $('#home').hidden) { showHome(true); openDetail('virt'); } else renderHome();
});
// acheter / vendre (au cours du jour ou d'une date passée)
let vt = { kind: 'buy', sym: null, cur: '', name: '', priceAuto: true };
function openVTrade(kind, sym = null, past = false) {
  vt = { kind, sym: null, cur: '', name: '', priceAuto: true };
  $('#vtTitle').textContent = t(kind === 'buy' ? (past ? 'Si j\'avais acheté…' : 'Acheter (argent fictif)') : 'Vendre');
  $('#vtSym').value = ''; $('#vtSymList').innerHTML = ''; $('#vtAmt').value = ''; $('#vtFee').value = ''; $('#vtNote').value = ''; $('#vtPrice').value = '';
  $('#vtDate').value = todayStr(); $('#vtDate').max = todayStr();
  $('#vtMode').value = kind === 'sell' ? 'qty' : 'eur';
  $('#vtErr').textContent = ''; $('#vtPrev').textContent = '';
  $('#vtDlg').showModal();
  if (sym) { vtPick(sym, S.quotes[sym]?.name || ''); if (kind === 'sell') { const h = virtCalc(S.virt.find((p) => p.id === S.virtSel)).rows.find((r) => r.symbol === sym); if (h) $('#vtAmt').value = String(+h.qty.toFixed(8)); vtPreview(); } }
  else { $('#vtSym').focus(); vtSuggest(''); }
  if (past) { const d = new Date(); d.setFullYear(d.getFullYear() - 1); $('#vtDate').value = d.toISOString().slice(0, 10); $('#vtDate').focus(); }
}
let vtSearchT = null;
function vtSuggest(q) {
  const Q = q.trim().toUpperCase();
  const pf = S.virt.find((p) => p.id === S.virtSel);
  const local = [...new Map([...(pf ? virtCalc(pf).rows.map((r) => [r.symbol, r.name]) : []), ...S.watch.map((w) => [w.symbol, w.name]), ...S.positions.map((p) => [p.symbol, p.name])])].filter(([s, n]) => !Q || s.toUpperCase().includes(Q) || (n || '').toUpperCase().includes(Q)).slice(0, 8);
  const draw = (list) => { $('#vtSymList').innerHTML = list.map(([s, n]) => `<button type="button" class="vt-opt" data-sym="${esc(s)}" data-name="${esc(n || '')}">${logoHtml(s)}<b>${esc(shortSym(s))}</b><small>${esc(n || '')}</small></button>`).join(''); };
  draw(local);
  clearTimeout(vtSearchT);
  if (Q.length >= 2) vtSearchT = setTimeout(async () => {
    try { const r = await api('/search?q=' + encodeURIComponent(q.trim())); const m = new Map(local); r.forEach((x) => { if (!m.has(x.symbol)) m.set(x.symbol, x.name); }); draw([...m].slice(0, 10)); } catch {}
  }, 250);
}
function vtPick(sym, name) {
  vt.sym = sym; vt.name = name; $('#vtSym').value = shortSym(sym) + (name ? ' · ' + name : ''); $('#vtSymList').innerHTML = '';
  vtPrice();
}
async function vtPrice() {   // cours : en direct pour aujourd'hui, clôture du jour pour une date passée
  if (!vt.sym) return;
  $('#vtErr').textContent = '';
  const d = $('#vtDate').value || todayStr();
  $('#vtPrice').placeholder = t('Recherche du cours…');
  try {
    if (d >= todayStr()) {
      let q = S.quotes[vt.sym];
      if (!q) { const r = await api('/quotes?symbols=' + encodeURIComponent(vt.sym)); S.quotes = { ...S.quotes, ...r }; q = S.quotes[vt.sym]; }
      if (q) { vt.cur = q.currency || ''; if (vt.priceAuto) $('#vtPrice').value = String(q.price); }
    } else {
      const end = Date.parse(d + 'T23:59:59Z') / 1000, sym = encodeURIComponent(vt.sym);
      const get = async (q) => { const r = await api(`/candles?symbol=${sym}&${q}`); if (r?.currency) vt.cur = r.currency; return r?.candles || r || []; };
      let bars = await get('tf=1d'), hit = null;
      for (let k = 0; k < 6 && bars.length; k++) {   // remonte le temps par pages jusqu'à la date voulue
        if (bars[0].time <= end) { hit = [...bars].reverse().find((b) => b.time <= end); break; }
        bars = await get(`tf=1d&before=${bars[0].time}`);
      }
      if (!hit) hit = [...(await get('tf=1w'))].reverse().find((b) => b.time <= end);
      if (!S.quotes[vt.sym]) { try { S.quotes = { ...S.quotes, ...(await api('/quotes?symbols=' + encodeURIComponent(vt.sym))) }; } catch {} }
      vt.cur = vt.cur || S.quotes[vt.sym]?.currency || '';
      if (hit && vt.priceAuto) $('#vtPrice').value = String(+hit.close.toPrecision(8));
      if (!hit) $('#vtErr').textContent = t('Pas de cours trouvé pour cette date : saisissez-le à la main.');
    }
  } catch { $('#vtErr').textContent = t('Cours introuvable : saisissez-le à la main.'); }
  $('#vtPrice').placeholder = '';
  vtPreview();
}
const vtNum = (sel) => parseFloat(String($(sel).value).replace(',', '.').replace(/\s/g, ''));
function vtCompute() {
  const price = vtNum('#vtPrice'), amt = vtNum('#vtAmt'), fee = vtNum('#vtFee') || 0;
  if (!vt.sym || !(price > 0) || !(amt > 0)) return null;
  const rate = toEur(1, vt.cur) || 1;   // 1 unité de devise du symbole en euros
  const qty = $('#vtMode').value === 'eur' ? amt / (price * rate) : amt;
  return { qty, price, fee, eur: qty * price * rate };
}
function vtPreview() {
  const c = vtCompute();
  if (!c) { $('#vtPrev').textContent = ''; return; }
  const pf = S.virt.find((p) => p.id === S.virtSel), calc = virtCalc(pf);
  let txt = t('{0} {1} à {2} {3} = {4}', qtyTxt(c.qty), shortSym(vt.sym), fmt(c.price), vt.cur, money(c.eur, 2));
  if (calc.cash != null) txt += ' · ' + t('reste {0}', money(calc.cash + (vt.kind === 'buy' ? -1 : 1) * c.eur - c.fee, 2));
  $('#vtPrev').textContent = txt;
}
$('#vtSym').addEventListener('input', (e) => { vt.sym = null; vtSuggest(e.target.value); });
$('#vtSym').addEventListener('focus', (e) => { if (!vt.sym) vtSuggest(e.target.value); });
$('#vtSymList').addEventListener('click', (e) => { const b = e.target.closest('[data-sym]'); if (b) vtPick(b.dataset.sym, b.dataset.name); });
$('#vtDate').addEventListener('change', () => { vt.priceAuto = true; vtPrice(); });
$('#vtPrice').addEventListener('input', () => { vt.priceAuto = false; vtPreview(); });
['#vtAmt', '#vtFee', '#vtMode'].forEach((s) => $(s).addEventListener('input', vtPreview));
$('#vtForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  const pf = S.virt.find((p) => p.id === S.virtSel); if (!pf) return;
  if (!vt.sym) { $('#vtErr').textContent = t('Choisissez un symbole dans la liste.'); $('#vtSym').focus(); return; }
  const c = vtCompute(); if (!c) { $('#vtErr').textContent = t('Indiquez un montant et un cours.'); return; }
  const tr = { id: uid().replace(/[^a-z0-9]/gi, ''), date: $('#vtDate').value || todayStr(), kind: vt.kind, symbol: vt.sym, name: vt.name, qty: c.qty, price: c.price, cur: vt.cur, eur: c.eur, fee: c.fee, note: $('#vtNote').value.trim() };
  const bad = virtCheck(pf, tr); if (bad) { $('#vtErr').textContent = bad; return; }
  pf.trades.push(tr);
  await saveVirt(); $('#vtDlg').close(); refreshQuotes(); renderHome();
  toast(t(vt.kind === 'buy' ? 'Achat fictif enregistré' : 'Vente fictive enregistrée'));
});

// ---------- sentiment : indice crypto « peur et avidité » (0 à 100)
const SENTI = [[25, 'Peur extrême'], [45, 'Peur'], [56, 'Neutre'], [76, 'Avidité'], [101, 'Avidité extrême']];
const sentiLabel = (v) => t(SENTI.find((s) => v < s[0])[1]);
const sentiColor = (v) => `hsl(${Math.round(v * 1.2)} 72% 52%)`;   // rouge (peur) → jaune → vert (avidité)
function gaugeSvg(v, w = 120) {   // demi-cercle dégradé, repère à la valeur, chiffre au centre
  const r = 44, cx = 60, cy = 56, a = Math.PI * (1 - v / 100), x = cx + r * Math.cos(a), y = cy - r * Math.sin(a);
  return `<svg class="gauge" viewBox="0 0 120 70" width="${w}" role="img" aria-label="${esc(t('Sentiment'))} ${v}/100 · ${esc(sentiLabel(v))}">
    <defs><linearGradient id="gGrad" x1="0" x2="1"><stop offset="0" stop-color="hsl(0 72% 52%)"/><stop offset=".5" stop-color="hsl(55 80% 52%)"/><stop offset="1" stop-color="hsl(120 60% 45%)"/></linearGradient></defs>
    <path d="M16 56 A44 44 0 0 1 104 56" fill="none" stroke="url(#gGrad)" stroke-width="9" stroke-linecap="round"/>
    <circle cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="6.5" fill="var(--text)" stroke="var(--panel)" stroke-width="2.5"/>
    <text x="60" y="58" text-anchor="middle" class="gauge-n">${v}</text></svg>`;
}
async function loadSentiment() {
  try { S.senti = await api('/sentiment'); } catch { S.senti = S.senti || null; }
  if (!$('#home').hidden) renderHome();
}
function sentiBox() {
  const d = S.senti?.days; if (!d?.length) return `<div class="h-empty">${esc(t('Indice en chargement…'))}</div>`;
  const v = d[0].v, y = d[1]?.v, w = d[7]?.v;
  return `<div class="senti-box">${gaugeSvg(v)}<b style="color:${sentiColor(v)}">${esc(sentiLabel(v))}</b>
    <span class="dim small">${y != null ? esc(t('hier {0}', y)) : ''}${w != null ? ' · ' + esc(t('il y a 7 j : {0}', w)) : ''}</span></div>`;
}
// sections de l'accueil repliables (clic sur le titre), état retenu
const secClosed = (k) => (store.get('home_closed', []) || []).includes(k);
const secHide = (k) => (secClosed(k) ? ' hidden' : '');
function hsec(k, title, n) {
  const c = secClosed(k);
  return `<button type="button" class="h-sec h-sec-btn${c ? ' closed' : ''}" data-sectog="${k}" aria-expanded="${!c}" title="${esc(t(c ? 'Déplier' : 'Replier'))}"><i>▾</i>${esc(t(title))}${c && n ? ` <span class="h-sec-n">${n}</span>` : ''}</button>`;
}
$('#home').addEventListener('click', (e) => {
  const b = e.target.closest('[data-sectog]'); if (!b) return;
  const k = b.dataset.sectog, list = (store.get('home_closed', []) || []).filter((x) => x !== k);
  if (!secClosed(k)) list.push(k);
  store.set('home_closed', list); renderHome();
});
function renderHome() {
  if ($('#home').hidden || S.homeDrag) return;   // pas de rafraîchissement pendant qu'on déplace une bulle
  if (S.homePage) return renderDetail();
  const pc = (q) => (q ? `<span class="${q.change_pct >= 0 ? 'up' : 'down'}">${fmtPct(q.change_pct)}</span>` : '');
  const cards = homeFavs().map((w) => {
    const q = S.quotes[w.symbol];
    return `<button class="h-card" data-sym="${esc(w.symbol)}" data-hkey="${esc(w.symbol)}">
      <div class="w-sym">${logoHtml(w.symbol, 'sm')} ${esc(shortSym(w.symbol))}</div><span></span>
      <div class="hp">${q ? fmtShort(q.price) + ' ' + esc(curSym(q.currency)) : '…'}</div><div class="hc">${pc(q)}</div>
      ${sparkSvg(sparks[w.symbol]?.vals)}
      <div class="w-name">${esc(w.name)} · ${esc(t('30 jours'))}</div></button>`;
  }).join('');
  const row = (w) => `<button class="h-row" data-sym="${esc(w.symbol)}"><div class="w-sym">${logoHtml(w.symbol, 'sm')} ${esc(shortSym(w.symbol))}</div><div>${S.quotes[w.symbol] ? fmtShort(S.quotes[w.symbol].price) : ''} &nbsp;<b>${pc(S.quotes[w.symbol])}</b></div></button>`;
  let total = 0, n = 0;
  for (const p of S.positions) { const q = S.quotes[p.symbol]; const v = q ? toEur(p.qty * q.price, q.currency) : null; if (v != null) { total += v; n++; } }
  const act = S.alarms.filter((a) => a.active);
  const ev = agendaEvents().slice(0, 5);
  const week = agendaEvents().filter((e) => e.t < Date.now() / 1000 + 7 * 86400);
  const none = (txt) => `<div class="h-empty">${esc(t(txt))}</div>`;
  $('#home').innerHTML = `<div class="h-wrap">
    <div class="h-head"><div><h1>${esc(t("Vue d'ensemble"))}</h1><span class="dim small">${esc(new Date().toLocaleDateString(LOC, { weekday: 'long', day: 'numeric', month: 'long' }))}</span></div><div class="h-head-acts"><button class="btn" data-page="guide">📖 ${esc(t('Guide'))}</button><button class="btn" data-hact="chart">📈 ${esc(t('Graphique'))} ›</button></div></div>
    ${hsec('fav', S.watch.some((w) => w.fav) ? 'Favoris' : 'Liste de suivi')}
    <div class="h-cards" data-zone="fav"${secHide('fav')}>${cards || none('Votre liste est vide.')}</div>
    ${week.length ? `${hsec('week', 'Cette semaine', week.length)}<div class="h-week"${secHide('week')}>${week.map((e) => `<button class="h-wk ${e.kind}" data-sym="${esc(e.sym)}"><b>${esc(new Date(e.t * 1000).toLocaleDateString(LOC, { weekday: 'short', day: 'numeric' }))}</b>${logoHtml(e.sym, 'sm')} ${esc(shortSym(e.sym))}<span>${esc(e.txt)}</span></button>`).join('')}</div>` : ''}
    ${hsec('today', "Aujourd'hui")}
    <div class="h-grid" data-zone="today"${secHide('today')}>${byOrder([
        ['virt', `<div class="h-box" data-page="virt" data-hkey="virt"><h3>${esc(t('Portefeuilles virtuels'))}<button data-page="virt">${esc(t('Détails'))} ›</button></h3>${virtBox()}</div>`],
        ['senti', `<div class="h-box" data-page="senti" data-hkey="senti"><h3>${esc(t('Sentiment'))}<button data-page="senti">${esc(t('Détails'))} ›</button></h3>${sentiBox()}</div>`],
        ['market', `<div class="h-box mkt-box" data-page="market:${mktDir()}" data-hkey="market"><h3>${esc(t('Marché'))}<button data-page="market:${mktDir()}">${esc(t('Détails'))} ›</button></h3>${marketBox()}</div>`],
        ['port', `<div class="h-box" data-page="port" data-hkey="port"><h3>${esc(t('Portefeuille'))}<button data-page="port">${esc(t('Détails'))} ›</button></h3>${n ? `<div class="h-big">${PV(money(total, 2))}</div>${portDay().n ? `<div class="h-sub ${portDay().eur >= 0 ? 'up' : 'down'}">${PV((portDay().eur >= 0 ? '+' : '') + money(portDay().eur, 2))} ${esc(t("aujourd'hui"))}</div>` : ''}` : none('Aucune position.')}</div>`],
        ['alarms', `<div class="h-box" data-page="alarms" data-hkey="alarms"><h3>${esc(t('Alarmes actives'))} (${act.length})<button data-page="alarms">${esc(t('Détails'))} ›</button></h3>${act.slice(0, 5).map((a) => `<button class="h-row" data-sym="${esc(a.symbol)}"><div class="w-sym">${logoHtml(a.symbol, 'sm')} ${esc(shortSym(a.symbol))}</div><div class="small">${alarmCond(a)}</div></button>`).join('') || none('Aucune alarme.')}</div>`],
        ['agenda', `<div class="h-box" data-page="agenda" data-hkey="agenda"><h3>${esc(t('Agenda'))}<button data-page="agenda">${esc(t('Détails'))} ›</button></h3>${ev.map((e) => `<button class="h-row" data-sym="${esc(e.sym)}"><div class="w-sym">${logoHtml(e.sym, 'sm')} ${esc(shortSym(e.sym))} <span class="dim small">${esc(e.txt)}</span></div><div class="small">${new Date(e.t * 1000).toLocaleDateString(LOC, { day: 'numeric', month: 'short' })}</div></button>`).join('') || none('Aucun évènement à venir pour les actions de votre liste.')}</div>`],
        ['plats', `<div class="h-box" data-page="plats" data-hkey="plats"><h3>${esc(t('Mes plateformes'))}<button data-page="plats">${esc(t('Détails'))} ›</button></h3>${platSummary().slice(0, 5).map((p) => `<button class="h-row" data-page="plats"><div class="w-sym"><span class="plat-tag">${esc(p.name)}</span>${p.due ? ` <span class="due-badge">${esc(t('à vérifier'))}</span>` : ''}</div><div class="small pv">${p.value ? money(p.value, 0) : ''}</div></button>`).join('') || none('Indiquez la plateforme de vos positions, ou ouvrez cette page pour noter votre marche à suivre.')}</div>`]
      ], 'today', (x) => x[0]).map((x) => x[1]).join('')}
    </div>
    ${hsec('news', 'Actualité')}
    <div id="newsBox"${secHide('news')}>${newsHtml()}</div></div>`;
}
// ---------- déplacer les bulles de l'accueil : souris = cliquer-glisser ; doigt = appui long puis glisser
(() => {
  let cand = null, drag = null, noClick = false;
  const zoneOf = (el) => el.closest('[data-zone]');
  $('#home').addEventListener('pointerdown', (e) => {
    if (e.button || S.homePage) return;
    const el = e.target.closest('[data-hkey]'); if (!el || !zoneOf(el)) return;
    cand = { el, x: e.clientX, y: e.clientY, id: e.pointerId, touch: e.pointerType !== 'mouse' };
    if (cand.touch) cand.timer = setTimeout(() => start(e.clientX, e.clientY), 420);
  });
  function start(x, y) {
    if (!cand) return;
    const el = cand.el, r = el.getBoundingClientRect();
    drag = { el, zone: zoneOf(el), dx: x - r.left, dy: y - r.top, ph: document.createElement('div') };
    drag.ph.className = 'h-ph'; drag.ph.style.height = r.height + 'px';
    el.after(drag.ph);
    Object.assign(el.style, { width: r.width + 'px', height: r.height + 'px', left: r.left + 'px', top: r.top + 'px' });
    el.classList.add('h-lift'); document.body.classList.add('h-dragging');
    S.homeDrag = true; navigator.vibrate?.(12);
    drag.lx = x; drag.ly = y; requestAnimationFrame(autoScroll);
  }
  // défilement automatique quand on approche le haut ou le bas de l'écran avec une bulle
  function autoScroll() {
    if (!drag) return;
    const box = $('#home'), r = box.getBoundingClientRect(), edge = Math.min(90, r.height * 0.15);
    const dyTop = drag.ly - r.top, dyBot = r.bottom - drag.ly;
    let v = 0;
    if (dyTop < edge) v = -Math.ceil(14 * (1 - Math.max(0, dyTop) / edge)) - 2;
    else if (dyBot < edge) v = Math.ceil(14 * (1 - Math.max(0, dyBot) / edge)) + 2;
    if (v) { const before = box.scrollTop; box.scrollTop += v; if (box.scrollTop !== before) move(drag.lx, drag.ly); }
    requestAnimationFrame(autoScroll);
  }
  function move(x, y) {
    const { el, zone, ph } = drag; drag.lx = x; drag.ly = y;
    el.style.left = x - drag.dx + 'px'; el.style.top = y - drag.dy + 'px';
    el.style.pointerEvents = 'none';
    const over = document.elementFromPoint(x, y)?.closest('[data-hkey]');
    el.style.pointerEvents = '';
    if (!over || over === el || zoneOf(over) !== zone) return;
    const r = over.getBoundingClientRect();
    const after = zone.dataset.zone === 'fav' || r.width > r.height ? x > r.left + r.width / 2 : y > r.top + r.height / 2;
    if (after) over.after(ph); else over.before(ph);
  }
  function end(save) {
    clearTimeout(cand?.timer);
    if (drag) {
      const { el, zone, ph } = drag;
      ph.replaceWith(el); el.classList.remove('h-lift'); el.removeAttribute('style'); document.body.classList.remove('h-dragging');
      if (save) store.set('home_order_' + zone.dataset.zone, [...zone.querySelectorAll(':scope > [data-hkey]')].map((x) => x.dataset.hkey));
      noClick = true; setTimeout(() => { noClick = false; }, 50);
      drag = null; S.homeDrag = false; renderHome();
    }
    cand = null;
  }
  document.addEventListener('pointermove', (e) => {
    if (!cand || e.pointerId !== cand.id) return;
    const far = Math.hypot(e.clientX - cand.x, e.clientY - cand.y);
    if (!drag) {
      if (cand.touch) { if (far > 10) end(false); return; }   // le doigt a bougé avant l'appui long : c'est un défilement
      if (far > 6) start(cand.x, cand.y); else return;
    }
    e.preventDefault(); move(e.clientX, e.clientY);
  });
  document.addEventListener('pointerup', () => end(true));
  document.addEventListener('pointercancel', () => end(!!drag));
  document.addEventListener('touchmove', (e) => { if (drag) e.preventDefault(); }, { passive: false });   // bloque le défilement pendant le déplacement
  document.addEventListener('contextmenu', (e) => { if (drag || cand?.touch) e.preventDefault(); });
  $('#home').addEventListener('click', (e) => { if (noClick) { e.stopPropagation(); e.preventDefault(); } }, true);
  window.addEventListener('keydown', (e) => { if (e.key === 'Escape' && drag) end(false); });
})();
// ---------------------------------------------------------- pages détaillées de l'accueil
function portDay() {
  let eur = 0, n = 0;
  for (const p of S.positions) {
    const q = S.quotes[p.symbol]; if (!q) continue;
    const v = toEur(p.qty * q.price, q.currency); if (v == null) continue;
    eur += v * q.change_pct / (100 + q.change_pct); n++;
  }
  return { eur, n };
}
function deltaOf(q) { return q.price * q.change_pct / (100 + q.change_pct); }
let hpChart = null, hpSeries = null;
function openDetail(page) {
  if (hpChart) { hpChart.remove(); hpChart = null; }
  if (page && page.startsWith('market')) { S.marketFilter = page.split(':')[1] || 'all'; page = 'market'; }
  S.homePage = page;
  $('#home').scrollTop = 0;
  renderHome();
  saveRoute();
  if (page === 'market') loadSparks(S.watch.slice(0, 40)).then(renderHome);
  if (page === 'port') { loadPortHistory().then(() => { renderHome(); drawPortDetailChart(); }); }
  if (page === 'agenda') loadAgenda(true).then(renderHome);
  if (page === 'plats') loadPlats().then(() => { S.platsFull = true; renderHome(); });
  if (page === 'alarms') loadAlarms().then(renderHome);
}
async function loadSparks(list) {
  await Promise.all(list.map(async (w) => {
    if (sparks[w.symbol] && Date.now() - sparks[w.symbol].at < 600e3) return;
    try { const c = await api(`/candles?symbol=${encodeURIComponent(w.symbol)}&tf=1d`); sparks[w.symbol] = { at: Date.now(), vals: c.candles.slice(-30).map((k) => k.close) }; } catch {}
  }));
}
function detailHead(title, sub = '', extra = '') {
  return `<div class="hd-head"><button class="hd-back" data-hact="back">‹ ${esc(t("Vue d'ensemble"))}</button>
    <div class="hd-title"><h1>${esc(title)}</h1>${sub ? `<span class="dim small">${sub}</span>` : ''}</div>${extra}</div>`;
}
const pcs = (v) => `<span class="${v >= 0 ? 'up' : 'down'}">${fmtPct(v)}</span>`;
function renderDetail() {
  const p = S.homePage;
  const none = (txt) => `<div class="h-empty">${esc(t(txt))}</div>`;
  const wrap = (html) => { $('#home').innerHTML = `<div class="h-wrap hd">${html}</div>`; };

  if (p === 'market' && S.marketFilter !== 'all' && movSrc(S.marketFilter) !== 'watch') {
    const dir = S.marketFilter, src = movSrc(dir), list = movList(dir, src);
    const seg = `<div class="seg small-seg">${[['up', 'Hausses'], ['down', 'Baisses']].map(([k, l]) => `<button data-hact="mf" data-v="${k}" class="${dir === k ? 'active' : ''}">${esc(t(l))}</button>`).join('')}</div>`;
    const lbl = { crypto: 'Cryptos : toutes les paires USDT assez échangées sur Binance, variation sur 24 h', stocks: 'Actions : la bourse américaine, variation sur la séance', all: 'Cryptos et actions ensemble' }[src];
    wrap(detailHead(t(dir === 'up' ? 'Plus fortes hausses du marché' : 'Plus fortes baisses du marché'), esc(t(lbl)), seg) + movSeg(dir) + `
      <div class="h-box mov-full">${list === null ? none('Chargement…') : list === false ? none('Classement indisponible pour le moment.') : movRowsHtml(list, 20, true) || none('Aucun symbole dans cette catégorie.')}</div>
      <p class="small dim">${esc(t('＋ ajoute l\'actif à votre liste de suivi. Un appui sur une ligne ouvre son graphique.'))}</p>`);
    return;
  }
  if (p === 'market') {
    const all = S.watch.filter((w) => S.quotes[w.symbol]).sort((a, b) => S.quotes[b.symbol].change_pct - S.quotes[a.symbol].change_pct);
    const up = all.filter((w) => S.quotes[w.symbol].change_pct > 0), down = all.filter((w) => S.quotes[w.symbol].change_pct < 0);
    const list = S.marketFilter === 'up' ? up : S.marketFilter === 'down' ? [...down].reverse() : all;
    const avg = all.length ? all.reduce((x, w) => x + S.quotes[w.symbol].change_pct, 0) / all.length : 0;
    const best = all[0], worst = all[all.length - 1];
    const seg = `<div class="seg small-seg">${[['all', 'Tous'], ['up', 'Hausses'], ['down', 'Baisses']].map(([k, l]) => `<button data-hact="mf" data-v="${k}" class="${S.marketFilter === k ? 'active' : ''}">${esc(t(l))}</button>`).join('')}</div>`;
    wrap(detailHead(t('Le marché aujourd\'hui'), esc(t('Votre liste de suivi, variation sur 24 h (cryptos) ou sur la séance (actions)')), seg) + `
      <div class="hd-stats">
        <div><span>${esc(t('En hausse'))}</span><b class="up">${up.length}</b></div>
        <div><span>${esc(t('En baisse'))}</span><b class="down">${down.length}</b></div>
        <div><span>${esc(t('Variation moyenne'))}</span><b>${pcs(avg)}</b></div>
        ${best ? `<div><span>${esc(t('Meilleur'))}</span><b>${esc(shortSym(best.symbol))} ${pcs(S.quotes[best.symbol].change_pct)}</b></div>` : ''}
        ${worst && worst !== best ? `<div><span>${esc(t('Moins bon'))}</span><b>${esc(shortSym(worst.symbol))} ${pcs(S.quotes[worst.symbol].change_pct)}</b></div>` : ''}
      </div>
      <div class="h-box hd-table">
        <div class="hd-row hd-th"><span>${esc(t('Symbole'))}</span><span>${esc(t('30 jours'))}</span><span>${esc(t('Prix'))}</span><span>${esc(t('Var.'))}</span><span>%</span></div>
        ${list.map((w) => { const q = S.quotes[w.symbol]; const d = deltaOf(q); return `<button class="hd-row" data-sym="${esc(w.symbol)}">
          <span class="w-sym">${logoHtml(w.symbol)}<span class="hd-n"><b>${esc(shortSym(w.symbol))}</b><small>${esc(w.name)}</small></span></span>
          <span>${sparkSvg(sparks[w.symbol]?.vals)}</span>
          <span>${fmtShort(q.price)} ${esc(curSym(q.currency))}</span>
          <span class="${d >= 0 ? 'up' : 'down'}">${d >= 0 ? '+' : '−'}${fmtShort(Math.abs(d))}</span>
          <span>${pcs(q.change_pct)}</span></button>`; }).join('') || none('Aucun symbole dans cette catégorie.')}
      </div>`);
    return;
  }

  if (p === 'port') {
    const rows = S.positions.map((pos) => {
      const q = S.quotes[pos.symbol]; const cur = q?.currency || '';
      const v = q ? toEur(pos.qty * q.price, cur) : null;
      const day = q && v != null ? v * q.change_pct / (100 + q.change_pct) : null;
      const cost = pos.cost ? toEur(pos.cost * pos.qty, cur) : null;
      return { idx: S.positions.indexOf(pos), pos, q, cur, v, day, cost, gain: v != null && cost != null ? v - cost : null, gainPct: v != null && cost ? (v / cost - 1) * 100 : null };
    });
    const srt = store.get('port_sort', null);   // { col, dir } ; null = ordre manuel
    if (srt && (PORT_COLS[srt.col] || srt.col === 'sym')) {
      const key = srt.col === 'sym' ? (r) => shortSym(r.pos.symbol) : PORT_COLS[srt.col].sort;
      rows.sort((a, b) => { const x = key(a), y = key(b);
        if (x == null && y == null) return 0; if (x == null) return 1; if (y == null) return -1;   // les valeurs inconnues toujours en bas
        return (typeof x === 'string' ? x.localeCompare(y) : x - y) * srt.dir; });
    }
    const arrow = (col) => srt?.col === col ? `<i class="sort-ar">${srt.dir > 0 ? '▲' : '▼'}</i>` : '';
    const total = rows.reduce((x, r) => x + (r.v || 0), 0);
    const day = portDay();
    const withCost = rows.filter((r) => r.gain != null);
    const gain = withCost.reduce((x, r) => x + r.gain, 0), cost = withCost.reduce((x, r) => x + (r.v - r.gain), 0);
    const top = `<div class="hd-stats">
        <div><span>${esc(t('Valeur totale'))}</span><b>${PV(money(total, 2))}</b></div>
        <div><span>${esc(t("Aujourd'hui"))}</span><b class="${day.eur >= 0 ? 'up' : 'down'}">${PV(moneySigned(day.eur))} ${total ? '(' + fmtPct(day.eur / (total - day.eur) * 100) + ')' : ''}</b></div>
        ${withCost.length ? `<div><span>${esc(t('Gain depuis l\'achat'))}</span><b class="${gain >= 0 ? 'up' : 'down'}">${PV(moneySigned(gain))} (${fmtPct(gain / cost * 100)})</b></div>` : ''}
        <div><span>${esc(t('Positions'))}</span><b>${rows.length}</b></div>
      </div>`;
    // répartition par plateforme (cliquer filtre le tableau)
    const byPlat = {};
    rows.forEach((r) => { const k = r.pos.platform || ''; byPlat[k] = (byPlat[k] || 0) + (r.v || 0); });
    const platKeys = Object.keys(byPlat).sort((a, b) => byPlat[b] - byPlat[a]);
    if (S.platFilter != null && !(S.platFilter in byPlat)) S.platFilter = null;
    const platBar = platKeys.length > 1 || platKeys[0] ? `<div class="plat-bar"><span class="small dim">${esc(t('Par plateforme'))}</span>
        ${platKeys.map((k) => `<button class="plat-pill ${S.platFilter === k ? 'active' : ''}" data-hact="platf" data-v="${esc(k)}"><b>${esc(k || t('Non précisée'))}</b> ${PV(money(byPlat[k], 0))} <small>${total ? fmt(byPlat[k] / total * 100, 0) + ' %' : ''}</small></button>`).join('')}
        ${S.platFilter != null ? `<button class="btn tiny" data-hact="platf" data-v="__all">✕ ${esc(t('Tout afficher'))}</button>` : ''}</div>` : '';
    const shown = S.platFilter != null ? rows.filter((r) => (r.pos.platform || '') === S.platFilter) : rows;
    const shownTotal = shown.reduce((x, r) => x + (r.v || 0), 0);
    S.portTotal = total;
    const seg = `<div class="seg small-seg" id="hpMode"><button data-hact="pm" data-v="real" class="${S.phMode === 'real' ? 'active' : ''}">${esc(t('Réel'))}</button><button data-hact="pm" data-v="sim" class="${S.phMode === 'sim' ? 'active' : ''}">${esc(t('Simulation'))}</button></div>
      <div class="seg small-seg">${[[30, '1M'], [90, '3M'], [365, '1A'], [0, 'Tout']].map(([v, l]) => `<button data-hact="pp" data-v="${v}" class="${S.phPer === v ? 'active' : ''}">${esc(t(l))}</button>`).join('')}</div>`;
    const cols = portCols();
    const vis = cols.filter((c) => c.on);
    const tpl = (list) => 'minmax(150px, 2fr) ' + list.map((c) => PORT_COLS[c.id].w).join(' ') + ' 70px';
    const mtpl = 'minmax(0, 1.5fr) ' + vis.slice(0, 2).map(() => 'auto').join(' ') + ' auto';
    const cell = (c, j, html, cls = '') => `<span class="${cls}${j >= 2 ? ' m-hide' : ''}${PORT_COLS[c.id].pv ? ' pv' : ''}">${html}</span>`;
    const menu = S.colMenu ? `<div class="col-menu" role="dialog" aria-label="${esc(t('Colonnes'))}">
        <div class="cm-head"><b>${esc(t('Colonnes'))}</b><span class="small dim">${esc(t('Cochez, puis montez ou descendez. Sur ordinateur, vous pouvez aussi glisser les titres.'))}</span><span class="small cm-mob">${esc(t('Sur téléphone, les 2 premières colonnes cochées sont affichées.'))}</span></div>
        ${cols.map((c, k) => `<div class="cm-row ${c.on ? '' : 'off'}">
          <button class="cm-check" data-hact="colon" data-v="${c.id}" aria-pressed="${c.on}">${c.on ? '✓' : ''}</button>
          <span class="cm-name">${esc(t(PORT_COLS[c.id].label))}</span>
          <button class="btn tiny" data-hact="colup" data-v="${c.id}" ${k ? '' : 'disabled'} title="${esc(t('Monter'))}">↑</button>
          <button class="btn tiny" data-hact="coldown" data-v="${c.id}" ${k < cols.length - 1 ? '' : 'disabled'} title="${esc(t('Descendre'))}">↓</button></div>`).join('')}
        <div class="cm-foot"><button class="btn tiny" data-hact="colreset">${esc(t('Par défaut'))}</button><button class="btn tiny primary" data-hact="colmenu">${esc(t('Terminé'))}</button></div>
      </div>` : '';
    const table = platBar + `<div class="h-box hd-table port" style="--cols:${tpl(vis)};--mcols:${mtpl}">
        <div class="hd-row hd-th"><span class="th-sym"><span class="th-sort" data-sort="sym" title="${esc(t('Trier'))}">${esc(t('Symbole'))}${arrow('sym')}</span><button class="btn tiny col-btn ${S.colMenu ? 'active' : ''}" data-hact="colmenu" title="${esc(t('Choisir et ranger les colonnes'))}">⚙ ${esc(t('Colonnes'))}</button></span>${vis.map((c, j) => `<span class="th-col${j >= 2 ? ' m-hide' : ''}" draggable="true" data-col="${c.id}" data-sort="${c.id}" title="${esc(t('Cliquer pour trier, glisser pour déplacer'))}">${esc(t(PORT_COLS[c.id].label))}${arrow(c.id)}</span>`).join('')}<span class="hd-actcell"></span></div>
        ${menu}
        ${shown.map((r) => { const i = r.idx; return `<div class="hd-row" data-sym="${esc(r.pos.symbol)}" role="button" tabindex="0"${srt ? '' : ` draggable="true" data-pos="${i}"`}>
          <span class="w-sym">${logoHtml(r.pos.symbol)}<span class="hd-n"><b>${esc(shortSym(r.pos.symbol))}</b>${r.pos.platform ? `<small class="plat-m">${esc(r.pos.platform)}</small>` : ''}${r.pos.note ? `<small title="${esc(r.pos.note)}">${linkify(r.pos.note)}</small>` : ''}</span></span>
          ${vis.map((c, j) => { const [h, cls] = PORT_COLS[c.id].cell(r, total); return cell(c, j, h, cls); }).join('')}<span class="hd-edit hd-actcell"><button class="btn tiny" data-hact="editpos" data-v="${i}" title="${esc(t('Modifier'))}">✎</button><button class="btn tiny" data-hact="delpos" data-v="${i}" title="${esc(t('Supprimer'))}">✕</button></span></div>`; }).join('')}
        ${shown.length > 1 ? `<div class="hd-row hd-total"><span>${esc(t('Total'))}${srt ? `<button class="btn tiny" data-hact="sortoff">${esc(t('Ordre manuel'))}</button>` : `<small class="dim">${esc(t('Glissez les lignes pour les ranger'))}</small>`}</span>${vis.map((c, j) => cell(c, j, PORT_COLS[c.id].total ? PORT_COLS[c.id].total(shown, shownTotal) : '', PORT_COLS[c.id].totalCls ? PORT_COLS[c.id].totalCls(shown) : '')).join('')}<span class="hd-actcell"></span></div>` : ''}
        ${shown.length ? '' : `<div class="h-empty">${esc(t('Aucune position.'))} ${esc(t('Ajoutez ce que vous détenez (BTC, actions, USDC…) pour suivre sa valeur et vos gains en direct.'))}</div>`}
      </div>`;
    if (document.getElementById('hpChart')) {   // mise à jour sans recréer le graphique
      $('#hpTop').innerHTML = top; $('#hpBottom').innerHTML = table; $('#hpSeg').innerHTML = seg; return;
    }
    wrap(detailHead(t('Portefeuille'), esc(fxNote()), `<div class="hd-acts"><button class="btn" data-hact="addpos">＋ ${esc(t('Position'))}</button><button class="btn primary" data-hact="addbuy">＋ ${esc(t('Achat (DCA)'))}</button><button class="btn" data-hact="explore" title="${esc(t("Explorer une adresse : voir tout ce qu'elle contient"))}">⌕ ${esc(t('Explorer une adresse'))}</button>${S.positions.some((p) => p.wallets?.length) ? `<button class="btn" data-hact="wrefresh" title="${esc(t('Relire les adresses suivies'))}">↻ ${esc(t('Adresses'))}</button>` : ''}</div>`) + `<div id="hpTop">${top}</div>
      <div class="h-box hd-chartbox"><div class="ph-bar" id="hpSeg">${seg}</div><div id="hpChart"></div><p id="hpNote" class="small dim ph-note"></p></div>
      <div id="hpBottom">${table}</div>`);
    drawPortDetailChart();
    return;
  }

  if (p === 'alarms') {
    const act = S.alarms.filter((a) => a.active), done = S.alarms.filter((a) => !a.active).sort((a, b) => (b.triggered_at || 0) - (a.triggered_at || 0));
    const dist = (a) => {
      const q = S.quotes[a.symbol]; if (!q) return '';
      if (a.kind === 'pct') return `${esc(t('Variation actuelle'))} ${pcs(q.change_pct)} · ${esc(t('seuil'))} ±${String(a.pct).replace('.', LANG === 'fr' ? ',' : '.')} %`;
      const gap = (a.price / q.price - 1) * 100;
      const prog = Math.max(0, Math.min(100, 100 - Math.abs(gap) * 10));
      return `${esc(t('Prix actuel'))} ${fmtShort(q.price)} ${esc(curSym(q.currency))} · ${esc(t('encore {0}', fmtPct(gap)))}<span class="hd-bar wide"><i style="width:${prog}%"></i></span>`;
    };
    const item = (a) => `<div class="hd-alarm ${a.active ? '' : 'done'}">
        <button class="w-sym" data-sym="${esc(a.symbol)}">${logoHtml(a.symbol)}<span class="hd-n"><b>${esc(shortSym(a.symbol))}</b><small>${esc(a.name)}</small></span></button>
        <div class="hd-ac"><div>${alarmCond(a)}</div><div class="small dim">${a.active ? dist(a) : esc(t('Déclenchée le {0} à {1}', new Date(a.triggered_at * 1000).toLocaleString(LOC, { dateStyle: 'short', timeStyle: 'short' }), fmt(a.triggered_price)))}${a.note ? ' · 📝 ' + esc(a.note) : ''}</div></div>
        <div class="hd-btns">${a.active ? '' : `<button class="btn tiny" data-hact="re" data-v="${esc(a.id)}">↻ ${esc(t('Réactiver'))}</button>`}<button class="btn tiny" data-hact="del" data-v="${esc(a.id)}">✕</button></div></div>`;
    wrap(detailHead(t('Alarmes'), esc(t('{0} actives, {1} déclenchées', act.length, done.length)), `<button class="btn primary" data-hact="newalarm">＋ ${esc(t('Nouvelle alarme'))}</button>`) + `
      <div class="h-sec">${esc(t('Actives'))}</div><div class="h-box">${act.map(item).join('') || none('Aucune alarme.')}</div>
      ${done.length ? `<div class="h-sec">${esc(t('Déclenchées'))}</div><div class="h-box">${done.map(item).join('')}</div>` : ''}`);
    return;
  }

  const PLAT_GUIDE = [["Le staking en bref", ["Staker, c'est immobiliser des cryptos pour aider un réseau à fonctionner, en échange de récompenses.", "Pour récupérer des cryptos stakées, il faut souvent une période de déblocage : de quelques jours à plusieurs semaines selon le réseau. Pendant ce temps, elles ne rapportent plus et ne peuvent pas être vendues.", "Sur une plateforme (Coinbase, Kraken…), la plateforme stake pour vous et garde une commission. Sur un Ledger, vous choisissez vous-même le validateur dans l'application officielle.", "Notez dans le mémo de la plateforme : quoi, combien, depuis quand, et comment l'arrêter."]], ["Avant chaque envoi", ["Le réseau doit être le même des deux côtés (par exemple Ethereum vers Ethereum). Un mauvais réseau peut faire perdre les fonds.", "Pour un premier envoi vers une nouvelle adresse, faites d'abord un petit envoi de test.", "Vérifiez les premiers et les derniers caractères de l'adresse après l'avoir collée.", "Certaines plateformes demandent un mémo ou un tag en plus de l'adresse : sans lui, les fonds peuvent ne pas arriver."]], ["Phrase de récupération", ["Ne la tapez jamais sur un site, un ordinateur ou un téléphone, et ne la prenez jamais en photo.", "Personne n'a de raison légitime de vous la demander : ni Ledger, ni une plateforme, ni un support technique.", "Ne l'écrivez pas non plus dans les mémos de NidPie : ils sont enregistrés sur votre serveur, pas sur papier."]], ["Garder une trace", ["Ajoutez chaque achat ou vente avec sa date, son prix et ses frais : NidPie en déduit votre quantité et votre prix moyen.", "Cet historique aide aussi à préparer ses obligations fiscales. Renseignez-vous auprès d'un conseiller ou du SPF Finances pour votre situation."]], ["À vérifier de temps en temps", ["Les récompenses de staking arrivent-elles toujours ?", "La plateforme a-t-elle changé ses conditions, ses frais ou la liste des cryptos proposées ?", "Le Ledger est-il à jour ? Faites les mises à jour uniquement depuis l'application officielle.", "Retirez les anciennes autorisations données à des applications ou des sites que vous n'utilisez plus."]]];
  if (p === 'virt') { renderVirt(wrap, none); return; }
  if (p === 'senti') {
    const d = S.senti?.days || [];
    if (!d.length) { wrap(detailHead(t('Sentiment du marché')) + none('Indice en chargement…')); return; }
    const v = d[0].v, days = [...d].reverse(), avg = Math.round(d.slice(0, 30).reduce((s, x) => s + x.v, 0) / Math.min(30, d.length));
    const bw = 100 / days.length;
    const bars = days.map((x, i) => `<rect x="${(i * bw + bw * 0.15).toFixed(2)}" y="${100 - x.v}" width="${(bw * 0.7).toFixed(2)}" height="${x.v}" rx="0.8" fill="${sentiColor(x.v)}"><title>${new Date(x.t * 1000).toLocaleDateString(LOC, { day: 'numeric', month: 'short' })} : ${x.v} · ${esc(sentiLabel(x.v))}</title></rect>`).join('');
    wrap(detailHead(t('Sentiment du marché'), esc(t('Indice crypto « peur et avidité », de 0 à 100, mis à jour chaque jour'))) + `
      <div class="senti-top">${gaugeSvg(v, 220)}<div><b class="senti-big" style="color:${sentiColor(v)}">${esc(sentiLabel(v))}</b>
        <div class="hd-stats senti-stats">
          <div><span>${esc(t('Hier'))}</span><b>${d[1]?.v ?? '—'}</b></div>
          <div><span>${esc(t('Il y a 7 jours'))}</span><b>${d[7]?.v ?? '—'}</b></div>
          <div><span>${esc(t('Moyenne 30 jours'))}</span><b>${avg}</b></div>
        </div></div></div>
      <div class="h-sec">${esc(t('Les 30 derniers jours'))}</div>
      <svg class="senti-bars" viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label="${esc(t('Les 30 derniers jours'))}">
        <line x1="0" x2="100" y1="50" y2="50" class="senti-mid"/>${bars}</svg>
      <div class="senti-scale small">${SENTI.map((s, i) => `<span><i style="background:${sentiColor([12, 35, 50, 65, 88][i])}"></i>${esc(t(s[1]))} (${i ? SENTI[i - 1][0] : 0}–${s[0] === 101 ? 100 : s[0] - 1})</span>`).join('')}</div>
      <div class="senti-help">
        <p>${esc(t("L'indice résume l'humeur du marché crypto à partir de la volatilité, des volumes, des réseaux sociaux, de la part du Bitcoin et des recherches en ligne."))}</p>
        <p>${esc(t("Une peur extrême veut dire que beaucoup vendent dans l'inquiétude ; une avidité extrême, que l'euphorie domine. Ce n'est pas un conseil d'achat ou de vente : seulement un thermomètre."))}</p>
        <p class="dim small">${esc(t('Source : alternative.me (indice Fear & Greed crypto).'))}</p>
      </div>`);
    return;
  }
  if (p === 'guide') {
    if (document.getElementById('guidePage') && !S.guideFull) return;   // pas de réaffichage pendant la lecture
    S.guideFull = false;
    const G = (window.NIDPIE_GUIDE || {})[LANG === 'en' ? 'en' : 'fr'] || [];
    wrap(detailHead(t("Guide d'utilisation"), esc(t('Tout ce que NidPie sait faire, rubrique par rubrique'))) + `<div id="guidePage">
      <div class="g-top"><input id="guideSearch" type="search" placeholder="${esc(t('Chercher dans le guide : alarme, Ledger, colonnes…'))}" autocomplete="off">
        <div class="g-toc">${G.map((g) => `<button data-gjump="${g.id}">${g.icon} ${esc(g.title)}</button>`).join('')}</div></div>
      <div class="g-list">${G.map((g, i) => `<details class="g-sec" id="g-${g.id}" ${i === 0 ? 'open' : ''}><summary><span class="g-ic">${g.icon}</span>${esc(g.title)}</summary><div class="g-body">${g.body}</div></details>`).join('')}</div>
      <p class="g-empty dim" hidden>${esc(t('Rien trouvé : essayez un autre mot.'))}</p>
    </div>`);
    return;
  }
  if (p === 'plats') {
    const list = platSummary();
    const card = (g) => {
      const i = g.info || {};
      const last = i.last_check ? new Date(i.last_check + 'T12:00:00').toLocaleDateString(LOC, { day: 'numeric', month: 'long', year: 'numeric' }) : '';
      return `<div class="plat-card ${g.due ? 'due' : ''}" data-plat="${esc(g.name)}">
        <div class="pc-head"><b>${esc(g.name)}</b><span class="pc-val pv" data-pval="${esc(g.name)}">${g.value ? money(g.value, 2) : ''}</span>${g.due ? `<span class="due-badge">${esc(t('à vérifier'))}</span>` : ''}</div>
        ${g.pos.length ? `<div class="pc-pos">${g.pos.map((p) => `<button class="pc-sym" data-sym="${esc(p.symbol)}">${logoHtml(p.symbol, 'sm')} ${esc(shortSym(p.symbol))}</button>`).join('')}</div>` : ''}
        <label class="small dim">${esc(t('Ma marche à suivre'))}</label>
        <textarea class="autogrow pc-memo" data-pmemo="${esc(g.name)}" rows="2" maxlength="5000" placeholder="${esc(t('ex : stacking ETH depuis mars, déblocage 7 jours, retrait vers le Ledger par le réseau Ethereum…'))}">${esc(i.memo || '')}</textarea>
        <div class="pc-links">${noteLinks(i.memo || '').map((l) => linkify(l)).join('')}</div>
        <div class="pc-foot">
          <label class="small">${esc(t('Rappel'))} <select data-pevery="${esc(g.name)}">${[[0, 'aucun'], [7, 'chaque semaine'], [30, 'chaque mois'], [90, 'tous les 3 mois'], [180, 'tous les 6 mois']].map(([d, l]) => `<option value="${d}" ${+(i.every_days || 0) === d ? 'selected' : ''}>${esc(t(l))}</option>`).join('')}</select></label>
          <span class="small dim">${last ? esc(t('Vérifié le {0}', last)) : ''}</span>
          <button class="btn tiny" data-hact="pcheck" data-v="${esc(g.name)}">✓ ${esc(t("Vérifié aujourd'hui"))}</button>
        </div></div>`;
    };
    if (document.getElementById('platPage') && !S.platsFull) {   // rafraîchissement des cours : on ne touche pas aux mémos en cours de saisie
      list.forEach((g) => { const el = document.querySelector(`[data-pval="${CSS.escape(g.name)}"]`); if (el) el.textContent = g.value ? money(g.value, 2) : ''; });
      return;
    }
    S.platsFull = false;
    wrap(detailHead(t('Mes plateformes'), esc(t('Votre marche à suivre et vos rappels, plateforme par plateforme'))) + `<div id="platPage">
      <div class="plat-warn small">🔒 ${esc(t("N'écrivez jamais ici votre phrase de récupération, vos mots de passe ou vos codes : ces mémos sont enregistrés sur votre serveur."))} <span id="platSaved" class="dim"></span></div>
      <div class="plat-grid">${list.map(card).join('')}
        <div class="plat-card add"><label class="small dim" for="platNew">${esc(t('Ajouter une plateforme'))}</label><div class="row"><input id="platNew" list="posPlatList" maxlength="40" placeholder="${esc(t('ex : Ledger, Coinbase, Trade Republic'))}"><button class="btn" data-hact="padd">＋</button></div></div>
      </div>
      <div class="h-sec">${esc(t('Guide : les bons réflexes'))}</div>
      <div class="guide">${PLAT_GUIDE.map(([h, items], k) => `<details ${S.guideOpen?.[k] ? 'open' : ''} data-gk="${k}"><summary>${esc(t(h))}</summary><ul>${items.map((x) => `<li>${esc(t(x))}</li>`).join('')}</ul></details>`).join('')}</div>
    </div>`);
    $$('#platPage textarea.autogrow').forEach(autogrow);
    return;
  }
  if (p === 'agenda') {
    const ev = agendaEvents();
    const rel = (ts) => { const d = Math.round((ts - Date.now() / 1000) / 86400); return d <= 0 ? t("aujourd'hui") : d === 1 ? t('demain') : t('dans {0} j', d); };
    const icon = { earn: '📊', div: '💶', pay: '💰' };
    let month = '';
    const list = ev.map((e) => {
      const m = new Date(e.t * 1000).toLocaleDateString(LOC, { month: 'long', year: 'numeric' });
      const head = m !== month ? `<div class="hd-month">${esc(m)}</div>` : ''; month = m;
      return head + `<button class="hd-ev ${e.kind}" data-sym="${esc(e.sym)}"><span class="hd-date"><b>${new Date(e.t * 1000).toLocaleDateString(LOC, { weekday: 'short', day: 'numeric' })}</b><small>${esc(rel(e.t))}</small></span>
        <span class="w-sym">${logoHtml(e.sym)}<b>${esc(shortSym(e.sym))}</b></span><span class="hd-evt">${icon[e.kind]} ${esc(e.txt)}</span></button>`;
    }).join('');
    const divs = agenda.data.filter((c) => c.dividend_rate || c.last_dividends?.length);
    wrap(detailHead(t('Agenda'), esc(t('Actions de votre liste et de votre portefeuille'))) + `
      <div class="hd-cols">
        <div><div class="h-sec">${esc(t('À venir'))}</div><div class="h-box">${list || none('Aucun évènement à venir pour les actions de votre liste.')}</div></div>
        <div><div class="h-sec">${esc(t('Dividendes'))}</div><div class="h-box">${divs.map((c) => `<div class="hd-div">
            <button class="w-sym" data-sym="${esc(c.symbol)}">${logoHtml(c.symbol)}<b>${esc(shortSym(c.symbol))}</b></button>
            <div class="right small">${c.dividend_rate ? `${fmt(c.dividend_rate, 2)} ${esc(curSym(c.currency))} ${esc(t('/ an'))}` : ''}${c.dividend_yield != null ? ` · <span class="up">${esc(t('rendement'))} ${fmt(c.dividend_yield, 2)} %</span>` : ''}</div>
            ${c.last_dividends?.length ? `<div class="hd-past">${esc(t('Derniers versements'))} : ${c.last_dividends.slice(0, 4).map(([d, v]) => `${new Date(d * 1000).toLocaleDateString(LOC, { month: 'short', year: '2-digit' })} ${fmt(v, 2)}`).join(' · ')}</div>` : ''}
          </div>`).join('') || none('Aucune action de votre liste ne verse de dividende.')}</div></div>
      </div>`);
  }
}
async function drawPortDetailChart() {
  const host = document.getElementById('hpChart'); if (!host) return;
  if (!hpChart) {
    hpChart = LWC.createChart(host, {
      autoSize: true, ...chartOpts(),
      layout: { background: { type: 'solid', color: T.panel }, textColor: T.dim, fontSize: 11, attributionLogo: false },
      grid: { vertLines: { visible: false }, horzLines: { color: T.sep } },
      rightPriceScale: { borderVisible: false }, timeScale: { borderVisible: false },
      localization: { locale: LOC, priceFormatter: (v) => (S.privacy ? '•••' : money(v, 0)) },
    });
    hpSeries = hpChart.addSeries(LWC.AreaSeries, { lineColor: T.accent, topColor: alpha(T.accent, 0.3), bottomColor: alpha(T.accent, 0.02), lineWidth: 2, priceLineVisible: false });
  }
  const token = (drawPortDetailChart.n = (drawPortDetailChart.n || 0) + 1);
  const mode = S.phMode || (phReal.length >= 2 ? 'real' : 'sim');
  let data = mode === 'real' ? phReal.map((x) => ({ time: dayTime(x.date), value: x.value })) : await simulate();
  if (token !== drawPortDetailChart.n || !hpSeries) return;   // un tracé plus récent a été demandé entre-temps
  if (S.phPer) { const from = Date.now() / 1000 - S.phPer * 86400; data = data.filter((x) => x.time >= from); }
  hpSeries.setData(data); hpChart.timeScale().fitContent();
  let note = '';
  if (data.length >= 2) { const a = data[0].value, b = data[data.length - 1].value; note = (S.privacy ? t('Sur la période') + ' :' : t('Sur la période : {0}', moneySigned(b - a))) + ` (${fmtPct((b / a - 1) * 100)})`; }
  if (S.phMode === 'real' && phReal.length < 2) note = t("L'historique réel se remplit d'un point par jour. En attendant, la simulation montre ce qu'aurait valu votre portefeuille actuel.");
  const el = document.getElementById('hpNote'); if (el) el.textContent = note;
}
// ---------- colonnes du portefeuille : ordre et visibilité choisis par l'utilisateur (gardés sur cet appareil)
const sign = (x) => (x >= 0 ? '+' : '');
const sum = (rows, f) => rows.reduce((x, r) => x + (f(r) || 0), 0);
const updn = (x) => (x >= 0 ? 'up' : 'down');
const PORT_COLS = {
  qty:   { label: 'Quantité', pv: true, w: '.8fr', sort: (r) => r.pos.qty, cell: (r) => [fmt(r.pos.qty, r.pos.qty % 1 ? 4 : 0), ''] },
  price: { label: 'Prix unitaire', w: '1fr', sort: (r) => (r.q ? toEur(r.q.price, r.cur) : null), cell: (r) => [r.q ? moneyFrom(r.q.price, r.cur) : '…', ''] },
  cost:  { label: "Prix d'achat", w: '1fr', sort: (r) => (r.pos.cost ? toEur(r.pos.cost, r.cur) : null), cell: (r) => [r.pos.cost ? moneyFrom(r.pos.cost, r.cur) : '<small class="dim">—</small>', ''] },
  invest:{ label: 'Investi', pv: true, w: '1fr', sort: (r) => r.cost, cell: (r) => [r.cost != null ? money(r.cost, 2) : '<small class="dim">—</small>', ''], total: (rows) => money(sum(rows, (r) => r.cost), 2) },
  value: { label: 'Valeur', pv: true, w: '1fr', sort: (r) => r.v, cell: (r) => [r.v != null ? money(r.v, 2) : '…', ''], total: (rows, total) => money(total, 2) },
  day:   { label: "Aujourd'hui", pv: true, w: '1fr', sort: (r) => r.day, cell: (r) => [r.day != null ? moneySigned(r.day) : '', updn(r.day || 0)],
           total: (rows) => { const d = sum(rows, (r) => r.day); return moneySigned(d); }, totalCls: (rows) => updn(sum(rows, (r) => r.day)) },
  dayPct:{ label: 'Var. %', w: '.7fr', sort: (r) => r.q?.change_pct ?? null, cell: (r) => [r.q ? fmtPct(r.q.change_pct) : '', updn(r.q?.change_pct || 0)],
           total: (rows, total) => { const d = sum(rows, (r) => r.day); return total - d ? fmtPct(d / (total - d) * 100) : ''; }, totalCls: (rows) => updn(sum(rows, (r) => r.day)) },
  gain:  { label: 'Gain', pv: true, w: '1.3fr', sort: (r) => r.gain, cell: (r) => [r.gain != null ? moneySigned(r.gain) + ' <small>' + fmtPct(r.gainPct) + '</small>' : '<small class="dim">' + esc(t("prix d'achat ?")) + '</small>', updn(r.gain || 0)],
           total: (rows) => { const w = rows.filter((r) => r.gain != null); if (!w.length) return ''; const g = sum(w, (r) => r.gain), c = sum(w, (r) => r.cost); return moneySigned(g) + ' <small>' + (c ? fmtPct(g / c * 100) : '') + '</small>'; },
           totalCls: (rows) => updn(sum(rows, (r) => r.gain)) },
  plat:  { label: 'Plateforme', w: '1fr', sort: (r) => (r.pos.platform || null), cell: (r) => [(r.pos.platform ? `<span class="plat-tag">${esc(r.pos.platform)}</span>` : '<small class="dim">—</small>') + (r.pos.wallets?.length ? `<span class="link-tag" title="${esc(t('Quantité suivie automatiquement sur la blockchain'))}">🔗</span>` : ''), 'plat-cell'] },
  gainPct:{ label: 'Gain %', w: '.8fr', sort: (r) => r.gainPct, cell: (r) => [r.gainPct != null ? fmtPct(r.gainPct) : '<small class="dim">—</small>', updn(r.gainPct || 0)] },
  share: { label: 'Part', w: '1fr', sort: (r) => r.v, cell: (r, total) => [`<span class="hd-bar"><i style="width:${total && r.v ? (r.v / total * 100).toFixed(1) : 0}%"></i></span>${total && r.v ? fmt(r.v / total * 100, 1) + ' %' : ''}`, ''], total: (rows) => S.portTotal ? fmt(sum(rows, (r) => r.v) / S.portTotal * 100, 1) + ' %' : '' },
};
const PORT_DEFAULT = [['plat', 1], ['qty', 1], ['price', 1], ['value', 1], ['day', 1], ['dayPct', 0], ['cost', 0], ['invest', 0], ['gain', 1], ['gainPct', 0], ['share', 1]];
// tri : 1er clic décroissant (les plus grosses valeurs en haut ; A→Z pour le symbole), 2e clic inverse, 3e clic revient à l'ordre manuel
function sortBy(col) {
  const cur = store.get('port_sort', null); const first = col === 'sym' || col === 'plat' ? 1 : -1;
  store.set('port_sort', cur?.col !== col ? { col, dir: first } : cur.dir === first ? { col, dir: -first } : null);
  renderHome();
}
function portCols() {
  const saved = (store.get('port_cols', null) || []).filter((c) => PORT_COLS[c.id]);
  const out = saved.map((c) => ({ id: c.id, on: !!c.on }));
  const def = mobile() ? [['value', 1], ['day', 1], ['gain', 1], ...PORT_DEFAULT.filter(([id]) => !['value', 'day', 'gain'].includes(id))] : PORT_DEFAULT;   // téléphone : valeur et jour d'abord
  def.forEach(([id, on]) => { if (!out.some((c) => c.id === id)) out.push({ id, on: !!on }); });   // nouvelles colonnes ajoutées plus tard
  return out;
}
function setPortCols(cols) { store.set('port_cols', cols); renderHome(); }
function colAction(a, v) {
  const cols = portCols(); const k = cols.findIndex((c) => c.id === v);
  if (a === 'colmenu') { S.colMenu = !S.colMenu; return renderHome(); }
  if (a === 'sortoff') { store.set('port_sort', null); return renderHome(); }
  if (a === 'colreset') { store.set('port_cols', null); return renderHome(); }
  if (k < 0) return;
  if (a === 'colon') { if (cols[k].on && cols.filter((c) => c.on).length === 1) return toast(t('Gardez au moins une colonne')); cols[k].on = !cols[k].on; }
  if (a === 'colup' && k > 0) [cols[k - 1], cols[k]] = [cols[k], cols[k - 1]];
  if (a === 'coldown' && k < cols.length - 1) [cols[k + 1], cols[k]] = [cols[k], cols[k + 1]];
  setPortCols(cols);
}
// rangement manuel des positions : glisser une ligne (souris, quand aucun tri n'est actif)
let dragPos = -1;
document.addEventListener('dragstart', (e) => { const row = e.target.closest?.('.hd-row[data-pos]'); if (!row) return; dragPos = +row.dataset.pos; row.classList.add('dragging'); e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', 'pos'); });
document.addEventListener('dragover', (e) => { const row = e.target.closest?.('.hd-row[data-pos]'); if (!row || dragPos < 0) return; e.preventDefault(); $$('.hd-row.drop-t, .hd-row.drop-b').forEach((x) => x.classList.remove('drop-t', 'drop-b')); const r = row.getBoundingClientRect(); row.classList.add(e.clientY < r.top + r.height / 2 ? 'drop-t' : 'drop-b'); });
document.addEventListener('dragend', () => { dragPos = -1; $$('.hd-row').forEach((x) => x.classList.remove('dragging', 'drop-t', 'drop-b')); });
document.addEventListener('drop', (e) => {
  const row = e.target.closest?.('.hd-row[data-pos]'); if (!row || dragPos < 0) return; e.preventDefault();
  const target = S.positions[+row.dataset.pos], moved = S.positions[dragPos]; dragPos = -1;
  if (!target || !moved || target === moved) return;
  const after = e.clientY >= row.getBoundingClientRect().top + row.getBoundingClientRect().height / 2;
  S.positions.splice(S.positions.indexOf(moved), 1);
  S.positions.splice(S.positions.indexOf(target) + (after ? 1 : 0), 0, moved);
  savePortfolio(); renderHome();
});
// titres de colonnes : clic = trier
$('#home').addEventListener('click', (e) => { const th = e.target.closest('[data-sort]'); if (th) { e.stopPropagation(); sortBy(th.dataset.sort); } }, true);
// glisser-déposer des titres de colonnes (souris)
let dragCol = null;
document.addEventListener('dragstart', (e) => { const th = e.target.closest?.('.th-col[data-col]'); if (!th) return; dragCol = th.dataset.col; th.classList.add('dragging'); e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', dragCol); });
document.addEventListener('dragover', (e) => { const th = e.target.closest?.('.th-col[data-col]'); if (!th || !dragCol) return; e.preventDefault(); $$('.th-col.drop-l, .th-col.drop-r').forEach((x) => x.classList.remove('drop-l', 'drop-r')); const r = th.getBoundingClientRect(); th.classList.add(e.clientX < r.left + r.width / 2 ? 'drop-l' : 'drop-r'); });
document.addEventListener('dragend', () => { dragCol = null; $$('.th-col').forEach((x) => x.classList.remove('dragging', 'drop-l', 'drop-r')); });
document.addEventListener('drop', (e) => {
  const th = e.target.closest?.('.th-col[data-col]'); if (!th || !dragCol) return; e.preventDefault();
  const r = th.getBoundingClientRect(); const after = e.clientX >= r.left + r.width / 2;
  const cols = portCols(); const from = cols.findIndex((c) => c.id === dragCol); if (from < 0 || th.dataset.col === dragCol) return;
  const [m] = cols.splice(from, 1); let to = cols.findIndex((c) => c.id === th.dataset.col); if (after) to++;
  cols.splice(to, 0, m); dragCol = null; setPortCols(cols);
});

async function detailAction(a, v) {
  if (a.startsWith('v-') || a.startsWith('vw-')) return virtAction(a, v);
  if (a === 'mov-src') { const [d, k] = v.split(':'); store.set('mov_src_' + d, k); if (k !== 'watch' && !S.movers) loadMovers(); return renderHome(); }
  if (a === 'mkt-dir') { store.set('mkt_dir', v); return renderHome(); }
  if (a === 'mov-add') { const b = document.querySelector(`[data-hact="mov-add"][data-v="${CSS.escape(v)}"]`); return addToWatchFrom(v, b?.dataset.n); }
  if (a === 'back') return openDetail(null);
  if (a === 'chart') { showHome(false); return mobile() ? setView('chart') : null; }
  if (a === 'mf') { S.marketFilter = v; saveRoute(); return renderHome(); }
  if (a === 'pm') { S.phMode = v; store.set('ph_mode', v); renderHome(); return drawPortDetailChart(); }
  if (a === 'pp') { S.phPer = +v; store.set('ph_per', S.phPer); renderHome(); return drawPortDetailChart(); }
  if (a.startsWith('col') || a === 'sortoff') return colAction(a, v);
  if (a === 'platf') { S.platFilter = v === '__all' || S.platFilter === v ? null : v; return renderHome(); }
  if (a === 'pcheck') { (S.plats[v] = S.plats[v] || { memo: '', every_days: 0, last_check: '' }).last_check = todayKey(); savePlats(); S.platsFull = true; return renderHome(); }
  if (a === 'padd') {
    const name = $('#platNew').value.trim(); if (!name) return $('#platNew').focus();
    if (!S.plats[name]) S.plats[name] = { memo: '', every_days: 0, last_check: '' };
    savePlats(); S.platsFull = true; return renderHome();
  }
  if (a === 'addpos') return openPosDialog();
  if (a === 'explore') return openExplore();
  if (a === 'addbuy') return openPosDialog(-1, true);
  if (a === 'wrefresh') return refreshWallets(true);
  if (a === 'editpos') return openPosDialog(+v);
  if (a === 'delpos') {
    const pos = S.positions[+v]; if (!pos) return;
    const before = snapPositions(); S.positions.splice(+v, 1); savePortfolio();
    return undoPositions(before, esc(t('Position {0} supprimée', shortSym(pos.symbol))));
  }
  if (a === 'newalarm') { showHome(false); if (mobile()) setView('chart'); return openAlarmDialog(); }
  try {
    if (a === 're') await api(`/alarms/${v}/reactivate`, { method: 'POST' });
    if (a === 'del') return deleteAlarm(v);
  } catch (err) { return toast('⚠ ' + esc(err.message)); }
  S.alarmRev = -1; await loadAlarms(); renderHome();
}

async function loadHomeData() {
  loadNews().then(renderHome);
  loadSentiment(); setInterval(loadSentiment, 30 * 60 * 1000);
  loadMovers(); setInterval(loadMovers, 5 * 60 * 1000);
  loadVirt().then(() => { refreshQuotes(); if (!$('#home').hidden) renderHome(); });
  refreshQuotes().then(renderHome);
  loadAgenda().then(renderHome).catch(() => {});
  await Promise.all(homeFavs().map(async (w) => {
    if (sparks[w.symbol] && Date.now() - sparks[w.symbol].at < 600e3) return;
    try { const c = await api(`/candles?symbol=${encodeURIComponent(w.symbol)}&tf=1d`); sparks[w.symbol] = { at: Date.now(), vals: c.candles.slice(-30).map((k) => k.close) }; } catch {}
  }));
  renderHome();
}
// guide : recherche et sommaire
$('#home').addEventListener('input', (e) => {
  if (e.target.id !== 'guideSearch') return;
  const q = e.target.value.trim().toLowerCase();
  let shown = 0;
  $$('#guidePage .g-sec').forEach((d) => {
    const hit = !q || d.textContent.toLowerCase().includes(q);
    d.hidden = !hit; if (hit) shown++;
    if (q) d.open = hit;
  });
  $('#guidePage .g-empty').hidden = shown > 0;
});
$('#home').addEventListener('click', (e) => {
  const b = e.target.closest('[data-gjump]'); if (!b) return;
  const d = document.getElementById('g-' + b.dataset.gjump); if (!d) return;
  d.hidden = false; d.open = true; d.scrollIntoView({ behavior: 'smooth', block: 'start' });
});
// mémos et rappels des plateformes
$('#home').addEventListener('input', (e) => {
  const m = e.target.closest('[data-pmemo]'); if (!m) return;
  const k = m.dataset.pmemo; (S.plats[k] = S.plats[k] || { memo: '', every_days: 0, last_check: '' }).memo = m.value;
  autogrow(m); const st = document.getElementById('platSaved'); if (st) st.textContent = '…';
  const links = m.parentElement.querySelector('.pc-links'); if (links) links.innerHTML = noteLinks(m.value).map((l) => linkify(l)).join('');
  savePlats();
});
$('#home').addEventListener('change', (e) => {
  const sel = e.target.closest('[data-pevery]'); if (!sel) return;
  const k = sel.dataset.pevery; (S.plats[k] = S.plats[k] || { memo: '', every_days: 0, last_check: '' }).every_days = +sel.value;
  if (+sel.value && !S.plats[k].last_check) S.plats[k].last_check = todayKey();   // le premier rappel tombe dans la période choisie
  savePlats(); S.platsFull = true; renderHome();
});
$('#home').addEventListener('toggle', (e) => { const d = e.target.closest?.('details[data-gk]'); if (d) (S.guideOpen = S.guideOpen || {})[d.dataset.gk] = d.open; }, true);
$('#home').addEventListener('keydown', (e) => { if (e.key === 'Enter' && e.target.id === 'platNew') { e.preventDefault(); detailAction('padd'); } });
// « NidPie » ramène toujours à la vue d'ensemble (même depuis une page détaillée)
$('#homeBtn').addEventListener('click', () => { if (!$('#home').hidden && S.homePage) openDetail(null); else if ($('#home').hidden) showHome(true); else { $('#home').scrollTop = 0; } });
// les commandes du graphique (unités de temps, comparer, indicateurs…) referment l'accueil
$('#top').addEventListener('click', (e) => {
  if (!$('#home').hidden && e.target.closest('#tfs button, #cmpBtn, #indBtn, #layoutBtn, #notesBtn, #alarmBtn, .quote')) showHome(false);
}, true);
$('#home').addEventListener('click', (e) => {
  const nd = e.target.closest('[data-nd]'), nl = e.target.closest('[data-nl]');
  if (nd) { S.newsDay = +nd.dataset.nd; $('#newsBox').innerHTML = newsHtml(); return; }
  if (nl) { S.newsLang = nl.dataset.nl; store.set('news_lang', S.newsLang); S.newsDay = 0; loadNews(true).then(() => { $('#newsBox').innerHTML = newsHtml(); }); return; }
  if (e.target.closest('a[href]')) return;   // lien d'article : nouvel onglet
  if (S.colMenu && !e.target.closest('.col-menu, .col-btn')) { S.colMenu = false; renderHome(); return; }   // clic à côté : ferme le menu des colonnes
  const act = e.target.closest('[data-hact]');
  if (act) return detailAction(act.dataset.hact, act.dataset.v);
  const go = e.target.closest('[data-go]'), sym = e.target.closest('[data-sym]');
  const page = !sym && e.target.closest('[data-page]');
  if (page) { openDetail(page.dataset.page); return; }
  if (go) { showHome(false); if (mobile()) setView(go.dataset.go); else showTab(go.dataset.go); }
  else if (sym) { loadSymbol(sym.dataset.sym); if (mobile()) setView('chart'); }
});

// ============================================================ appli Android
// ouvre un symbole (appui sur une ligne du widget)
window.vigieOpen = (sym) => { closeMenu(); $$('dialog[open]').forEach((d) => d.close()); setView('chart'); if (sym && sym !== S.symbol) loadSymbol(sym); };
// bouton retour du téléphone : ferme d'abord ce qui est ouvert ; renvoie true si quelque chose a été fermé
window.vigieBack = () => {
  if (document.querySelector('.ctx')) { closeMenu(); return true; }
  if (!document.querySelector('dialog[open]') && !$('#home').hidden) { if (S.homePage) openDetail(null); else showHome(false); return true; }
  const d = document.querySelector('dialog[open]'); if (d) { tryClose(d); return true; }
  if (/view-(watch|alarms|port|notes|agenda)/.test(document.body.className)) { setView('chart'); return true; }
  if (S.tool !== 'cursor' || S.selected) { setTool('cursor'); S.selected = null; updateDelBtn(); scheduleDraw(); return true; }
  return false;
};

// ============================================================ apparence (thème par appareil)
const THEME_BASE = {
  dark: { bg: '#0e1015', panel: '#14171e', text: '#e6e8ee', accent: '#f0b429', up: '#22c38e', down: '#f0505f' },
  light: { bg: '#f3f4f7', panel: '#ffffff', text: '#1b1f27', accent: '#c98a04', up: '#0f9a6b', down: '#d8394a' },
};
const THEME_KEYS = [['bg', 'Fond'], ['panel', 'Panneaux'], ['text', 'Texte'], ['accent', 'Accent'], ['up', 'Hausse'], ['down', 'Baisse']];
let THEME = store.get('theme', { mode: 'dark' });
function lum(h) { const n = parseInt(h.slice(1), 16); return (0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255; }
function applyThemeVars() {
  const r = document.documentElement;
  THEME_KEYS.forEach(([k]) => r.style.removeProperty('--' + k)); r.style.removeProperty('--on-accent');
  delete r.dataset.theme;
  if (THEME.mode === 'light') r.dataset.theme = 'light';
  if (THEME.mode === 'custom' && THEME.custom) {
    const c = THEME.custom;
    if (lum(c.bg) > 0.5) r.dataset.theme = 'light';
    THEME_KEYS.forEach(([k]) => c[k] && r.style.setProperty('--' + k, c[k]));
    r.style.setProperty('--on-accent', lum(c.accent) > 0.55 ? '#1a1405' : '#ffffff');
  }
}
function setTheme(th) { THEME = th; store.set('theme', th); applyThemeVars(); applyChartTheme(); renderThemeUI(); }
function renderThemeUI() {
  $$('#themeSeg button').forEach((b) => b.classList.toggle('active', b.dataset.mode === THEME.mode));
  $('#themeCustom').hidden = THEME.mode !== 'custom';
  if (THEME.mode === 'custom') {
    $('#themeColors').innerHTML = THEME_KEYS.map(([k, l]) => `<label class="tc"><input type="color" data-tk="${k}" value="${THEME.custom[k]}"><span>${t(l)}</span></label>`).join('');
  }
}
$('#themeSeg').addEventListener('click', (e) => {
  const b = e.target.closest('[data-mode]'); if (!b) return;
  const mode = b.dataset.mode;
  if (mode === 'custom') setTheme({ mode, custom: THEME.custom || { ...THEME_BASE[THEME.mode === 'light' ? 'light' : 'dark'] } });
  else setTheme({ ...THEME, mode });
});
$('#themeColors').addEventListener('input', (e) => {
  const k = e.target.dataset.tk; if (!k) return;
  THEME.custom[k] = e.target.value; store.set('theme', THEME); applyThemeVars(); applyChartTheme();
});
$('#themeFromDark').addEventListener('click', () => setTheme({ mode: 'custom', custom: { ...THEME_BASE.dark } }));
$('#themeFromLight').addEventListener('click', () => setTheme({ mode: 'custom', custom: { ...THEME_BASE.light } }));
$('#langSel').value = LANG;
$('#langSel').addEventListener('change', (e) => {
  store.set('lang', e.target.value);
  api('/telegram', { method: 'PUT', body: { lang: e.target.value } }).catch(() => {}).finally(() => location.reload());
});

// ============================================================ démarrage
let started = false;
// ---------- version du site, en bas à gauche : à jour, mise à jour en préparation, en cours d'installation, à recharger
const PAGE_V = (document.querySelector('link[href*="app.css?v="]')?.getAttribute('href') || '').split('v=')[1] || '';
let verState = 'ok', verNext = null;
function renderVerBadge() {
  const b = $('#verBadge'), v = S.version;
  if (!v) { b.hidden = true; return; }
  const txt = {
    dev: t('version de développement'),
    ok: t('à jour'),
    build: t('mise à jour en préparation'),
    install: t("n° {0} en cours d'installation", verNext),
    reload: t('nouvelle version installée · recharger'),
    down: t('serveur en redémarrage…'),
    unknown: '',
  }[verState];
  b.className = 'ver-badge s-' + verState;
  // date et heure de la dernière mise à jour (moment de la publication sur GitHub)
  const d = S.buildDate ? new Date(S.buildDate) : null;
  const when = d && !isNaN(d) ? d.toLocaleString(LOC, { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' }) : '';
  b.innerHTML = `<i></i>${esc(v === 'dev' ? 'dev' : 'v' + v)}${when ? `<span class="vb-d"> · ${esc(when)}</span>` : ''}${txt ? `<span class="vb-t"> · ${esc(txt)}</span>` : ''}`;
  b.title = verState === 'reload' ? t('Cliquez pour charger la nouvelle version') : t('Version du site · cliquez pour les détails');
  b.hidden = false;
}
async function checkVerBadge() {
  if (document.hidden) return;
  try {
    const p = await fetch('api/ping', { cache: 'no-store' }).then((r) => { if (!r.ok) throw 0; return r.json(); });
    S.version = p.version; S.buildDate = p.build_date;
  } catch { verState = 'down'; return renderVerBadge(); }
  if (S.version === 'dev') { verState = 'dev'; return renderVerBadge(); }
  if (PAGE_V && PAGE_V !== '__V__' && PAGE_V !== S.version) { verState = 'reload'; return renderVerBadge(); }
  try {
    const r = await fetch('https://api.github.com/repos/Cedwik/NidPie/actions/runs?branch=main&per_page=6').then((x) => { if (!x.ok) throw 0; return x.json(); });
    const runs = r.workflow_runs || [], cur = +S.version;
    const okMax = Math.max(0, ...runs.filter((x) => x.conclusion === 'success').map((x) => x.run_number));
    const building = runs.some((x) => x.status !== 'completed' && x.run_number > cur);
    if (okMax > cur) { verState = 'install'; verNext = okMax; }
    else verState = building ? 'build' : 'ok';
  } catch { verState = 'unknown'; }
  renderVerBadge();
}
$('#verBadge').addEventListener('click', () => {
  if (verState === 'reload') return location.reload();
  openSettings(); setTab('data');
  $('#verInst')?.scrollIntoView({ block: 'center' });
});
document.addEventListener('visibilitychange', () => { if (!document.hidden) checkVerBadge(); });

async function start() {
  if (started) { $('#app').hidden = false; return; }
  started = true;
  renderVerBadge(); checkVerBadge(); setInterval(checkVerBadge, 3 * 60 * 1000);
  $('#app').hidden = false;
  loadAvatar();
  renderTfs(); initChart();
  try { await loadWatch(); } catch { return; }
  await loadPortfolio();
  await loadSymbol(S.symbol, S.tf);
  loadAlarms(); refreshQuotes();
  setLayout(LAYOUT);
  S.routing = true; try { restoreRoute(); } finally { S.routing = false; }
  $('#sortBtn').classList.toggle('on', S.sort !== 'manual');
  matchMedia('(max-width: 860px)').addEventListener('change', () => setLayout(LAYOUT));
  setInterval(refreshQuotes, 10000);
  setInterval(refreshCandles, 12000);
  setInterval(loadAlarms, 15000);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) { refreshQuotes(); refreshCandles(); loadAlarms(); } });
}

if ('serviceWorker' in navigator && window.isSecureContext) navigator.serviceWorker.register('sw.js').catch(() => {});

(async () => {
  if (!CODE) return showLogin();
  try { const r = await api('/auth/check'); S.version = r.version; S.buildDate = r.build_date; start(); } catch { /* showLogin déjà appelé si 401 */ if (!$('#login').hidden) return; toast('Serveur injoignable'); }
})();
})();
