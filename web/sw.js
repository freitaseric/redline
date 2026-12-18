// RL-011 (D-09): service worker of one build. web/build.sh stamps VERSION (hash of the artifacts) and
// FILES (path and SRI hash of every file of the build), so sw.js changes whenever any file does.
// The precache fetches each file with its hash: a server that already holds files of another build
// fails the install, and the previous version keeps serving. Everything, navigations included, is
// served from this version's cache only, so a page never mixes files of two builds.
// No skipWaiting on install: a new version waits until the player accepts it (page) or every tab closes.
const VERSION = "@version@";
const FILES = @files@;
const PREFIX = `redline:${registration.scope}:`;
const CACHE = PREFIX + VERSION;

// A failed install leaves its partial cache: the active worker may be using the same one (a server rolled
// back to the active version). No worker serves a partial cache, and the next activation deletes it.
self.addEventListener("install", (event) => {
  event.waitUntil(
    caches.open(CACHE).then((cache) =>
      Promise.all(
        FILES.map(([path, integrity]) =>
          fetch(path, { cache: "reload", redirect: "error", integrity }).then((response) => {
            if (!response.ok) throw new Error(`${path}: HTTP ${response.status}`);
            return cache.put(path, response);
          }),
        ),
      ),
    ),
  );
});

// Only caches of this scope: other builds on the same origin keep theirs.
self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k.startsWith(PREFIX) && k !== CACHE).map((k) => caches.delete(k))),
    ),
  );
});

self.addEventListener("message", (event) => {
  if (event.data === "activate-update") self.skipWaiting();
});

self.addEventListener("fetch", (event) => {
  if (event.request.method !== "GET") return;
  // Any navigation in scope gets this version's page, whatever its query (?bench, ?cold).
  const key = event.request.mode === "navigate" ? "index.html" : event.request;
  event.respondWith(
    caches
      .open(CACHE)
      .then((cache) => cache.match(key))
      // A broken Cache Storage must not keep the page from opening.
      .catch(() => undefined)
      .then((cached) => cached ?? fetch(event.request)),
  );
});
