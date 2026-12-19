const CACHE = "menage-v14";
const SHELL = [
  "/",
  "/offline.html",
  "/manifest.webmanifest",
  "/icon.svg",
  "/api/icons/icon-192.png",
  "/icon-512.png",
  "/icon-maskable-512.png",
];

self.addEventListener("install", (e) => {
  // langsung aktif supaya handler push terbaru terpakai di PWA yang sudah terpasang
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(SHELL)).then(() => self.skipWaiting()));
});

self.addEventListener("activate", (e) => {
  e.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim())
  );
});

self.addEventListener("message", (e) => {
  if (e.data === "SKIP_WAITING") self.skipWaiting();
});

// ponytail: aset ber-hash cache-first, dokumen network-first supaya deploy baru langsung terpakai.
const isAsset = (p) => p.startsWith("/_next/static/") || /\.(js|css|png|svg|woff2?|ico|webmanifest)$/.test(p);

self.addEventListener("fetch", (e) => {
  const req = e.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (url.origin !== location.origin) return;
  if (url.pathname.startsWith("/api/")) return;

  if (isAsset(url.pathname)) {
    e.respondWith(
      caches.match(req).then((hit) => hit || fetch(req).then((res) => {
        if (res.ok && res.type === "basic") caches.open(CACHE).then((c) => c.put(req, res.clone()));
        return res;
      }))
    );
    return;
  }

  e.respondWith(
    fetch(req)
      .then((res) => {
        if (res.ok && res.type === "basic") caches.open(CACHE).then((c) => c.put(req, res.clone()));
        return res;
      })
      .catch(() =>
        caches.match(req).then(
          (hit) => hit || caches.match("/offline.html").then((off) => off || caches.match("/"))
        )
      )
  );
});

// Push notification: pengingat tagihan (backend kirim 5 hari sebelum jatuh tempo).
self.addEventListener("push", (e) => {
  let data = {};
  try { data = e.data ? e.data.json() : {}; } catch (_) { data = { title: "Menage", body: e.data ? e.data.text() : "" }; }
  const title = data.title || "Menage";
  e.waitUntil(
    self.registration.showNotification(title, {
      body: data.body || "",
      icon: "/api/icons/icon-192.png",
      badge: "/api/icons/icon-192.png",
      tag: data.tag || undefined,
      renotify: true,
      data: { url: data.url || "/" },
    })
  );
});

self.addEventListener("notificationclick", (e) => {
  e.notification.close();
  const target = new URL((e.notification.data && e.notification.data.url) || "/", self.location.origin).href;
  e.waitUntil(
    self.clients.matchAll({ type: "window", includeUncontrolled: true }).then((list) => {
      for (const c of list) {
        if (c.url.startsWith(self.location.origin) && "focus" in c) {
          c.navigate(target);
          return c.focus();
        }
      }
      return self.clients.openWindow(target);
    })
  );
});
