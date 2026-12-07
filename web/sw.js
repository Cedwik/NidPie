// NidPie — service worker : met en cache l'interface pour un lancement instantané.
const CACHE = 'vigie-v25';
const SHELL = ['./', 'index.html', 'app.css', 'app.js', 'i18n.js', 'theme-boot.js', 'vendor/lightweight-charts.standalone.production.js', 'manifest.webmanifest', 'icons/icon-192.png', 'icons/mark.png'];
self.addEventListener('install', (e) => { e.waitUntil(caches.open(CACHE).then((c) => c.addAll(SHELL))); self.skipWaiting(); });
self.addEventListener('activate', (e) => {
  e.waitUntil(caches.keys().then((ks) => Promise.all(ks.filter((k) => k !== CACHE).map((k) => caches.delete(k)))));
  self.clients.claim();
});
self.addEventListener('fetch', (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== 'GET' || url.pathname.includes('/api/') || url.pathname.includes('/download/') || url.search) return;   // jamais d'adresse avec paramètres (code d'accès) en cache
  // réseau d'abord, en revalidant toujours auprès du serveur (jamais une copie périmée), cache seulement hors ligne
  e.respondWith(fetch(url.href, { cache: 'no-cache', credentials: 'same-origin' }).then((r) => {
    const copy = r.clone(); caches.open(CACHE).then((c) => c.put(e.request, copy)); return r;
  }).catch(() => caches.match(e.request)));
});
self.addEventListener('notificationclick', (e) => { e.notification.close(); e.waitUntil(self.clients.openWindow('./')); });
