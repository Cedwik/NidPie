/* Thème et langue appliqués avant l'affichage (évite un flash de couleurs). Fichier séparé : la politique de sécurité interdit les scripts en ligne. */
(function () { try {
  var r = document.documentElement, g = function (k) { var v = localStorage.getItem('vigie_' + k); return v ? JSON.parse(v) : null; };
  var t = g('theme') || { mode: 'dark' };
  var lum = function (h) { var n = parseInt(h.slice(1), 16); return (0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255; };
  if (t.mode === 'light') r.dataset.theme = 'light';
  if (t.mode === 'custom' && t.custom) {
    if (lum(t.custom.bg) > 0.5) r.dataset.theme = 'light';
    ['bg', 'panel', 'text', 'accent', 'up', 'down'].forEach(function (k) { if (t.custom[k]) r.style.setProperty('--' + k, t.custom[k]); });
    r.style.setProperty('--on-accent', lum(t.custom.accent) > 0.55 ? '#1a1405' : '#ffffff');
  }
  var l = g('lang') || ((navigator.language || 'fr').slice(0, 2) === 'fr' ? 'fr' : 'en');
  r.lang = l;
} catch (e) {} })();
