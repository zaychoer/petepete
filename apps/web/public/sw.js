// Petepete lightweight PWA Service Worker (v5 - Petepete v2 brand & Piko assets)
// Never caches /api/* or /media/* range-streamed videos so data & playback stay live.
const CACHE_NAME = 'petepete-shell-v5';
const PRECACHE_URLS = [
  '/',
  '/manifest.webmanifest?v=4',
  '/favicon.ico?v=4',
  '/brand/logo.webp',
  '/brand/piko.webp',
  '/brand/hitung.webp',
  '/brand/sukses.webp',
  '/icons/icon-192.png?v=4',
  '/icons/icon-512.png?v=4',
  '/icons/apple-touch-icon.png?v=4',
];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches
      .open(CACHE_NAME)
      .then((cache) => cache.addAll(PRECACHE_URLS))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k))),
      )
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (event) => {
  const req = event.request;
  if (req.method !== 'GET') return;

  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;
  if (url.pathname.startsWith('/api/') || url.pathname.startsWith('/media/')) return;

  event.respondWith(
    fetch(req)
      .then((res) => {
        if (res && res.status === 200 && res.type === 'basic') {
          const clone = res.clone();
          caches.open(CACHE_NAME).then((cache) => cache.put(req, clone)).catch(() => {});
        }
        return res;
      })
      .catch(() => caches.match(req).then((hit) => hit || caches.match('/'))),
  );
});
