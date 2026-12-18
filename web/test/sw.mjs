// RL-011: checks web/sw.js against fake caches and server. Run: node web/test/sw.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const SCOPE = "http://localhost/game/";
const source = readFileSync(new URL("../sw.js", import.meta.url), "utf8");
const store = new Map(); // cache name -> Map(url -> body)
const server = new Map();
const url = (r) => new URL(r.url ?? r, SCOPE).href;
const caches = {
  open: async (name) => {
    if (!store.has(name)) store.set(name, new Map());
    const cache = store.get(name);
    return { put: async (k, r) => void cache.set(url(k), r.body), match: async (k) => cache.get(url(k)) };
  },
  keys: async () => [...store.keys()],
  delete: async (name) => store.delete(name),
};
// The fake hash of a file is its content, so a file of another build fails like SRI does.
const fetch = async (request, options = {}) => {
  const body = server.get(url(request));
  if (options.integrity && options.integrity !== body) throw new TypeError("integrity mismatch");
  return options.integrity ? { ok: true, body } : `network:${body}`;
};
const worker = (version, files) => {
  const on = {};
  const self = { addEventListener: (type, f) => (on[type] = f), skipWaiting: () => (self.skipped = true) };
  const code = source.replace('"@version@"', JSON.stringify(version)).replace("@files@", JSON.stringify(files));
  vm.runInNewContext(code, { self, caches, fetch, URL, registration: { scope: SCOPE } });
  const wait = (type, event) => {
    let result;
    on[type]({ ...event, waitUntil: (p) => (result = p), respondWith: (p) => (result = p) });
    return result;
  };
  return { self, wait, get: (path, mode) => wait("fetch", { request: { url: SCOPE + path, method: "GET", mode } }) };
};
const publish = (files) => files.forEach(([path, body]) => server.set(SCOPE + path, body));
const build = (v) => [["index.html", `html-${v}`], ["redline.js", `js-${v}`], ["redline_bg.wasm", `wasm-${v}`]];
const name = (v) => `redline:${SCOPE}:${v}`;

store.set("redline:http://localhost/other/:v0", new Map());
publish(build("v1"));
const v1 = worker("v1", build("v1"));
await v1.wait("install");

// Half-published v2: the install fails and v1 keeps serving v1 only.
publish(build("v2").slice(0, 2));
const v2 = worker("v2", build("v2"));
await assert.rejects(v2.wait("install"), /integrity/);
assert.equal(await v1.get("?bench", "navigate"), "html-v1");
assert.equal(await v1.get("redline.js"), "js-v1");

// Rolled back to v1 with a .wasm of v2: reinstalling v1 fails without touching the cache in use.
publish([...build("v1").slice(0, 2), build("v2")[2]]);
await assert.rejects(worker("v1", build("v1")).wait("install"), /integrity/);
assert.equal(await v1.get("", "navigate"), "html-v1");
assert.equal(await v1.get("redline_bg.wasm"), "wasm-v1");

// Fully published: it installs without activating by itself, then replaces only this scope's caches.
publish(build("v2"));
await v2.wait("install");
assert.ok(!v2.self.skipped);
assert.equal(await v1.get("redline_bg.wasm"), "wasm-v1");
v2.wait("message", { data: "activate-update" });
assert.ok(v2.self.skipped);
await v2.wait("activate");
assert.deepEqual([...store.keys()].sort(), [name("v2"), "redline:http://localhost/other/:v0"].sort());
assert.equal(await v2.get("", "navigate"), "html-v2");
// Not in the build (e.g. the ?cold .wasm): straight from the network.
assert.equal(await v2.get("redline_bg.wasm?1"), "network:undefined");
// Broken Cache Storage: the page still opens, from the network.
caches.open = async () => { throw new Error("storage"); };
assert.equal(await v2.get("index.html", "navigate"), "network:html-v2");
console.log("sw: ok");
