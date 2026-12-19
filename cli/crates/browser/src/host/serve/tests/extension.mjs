import { writeSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [folder, origin] = process.argv.slice(2);
const LIFETIME_MS = 30000;
const stored = {};
const listeners = { message: [] };

function report(line) {
  writeSync(1, `${JSON.stringify(line)}\n`);
}

function page(path) {
  return import(pathToFileURL(join(folder, path)).href);
}

function sandboxWindow() {
  const inside = {
    postMessage(message) {
      report({ sandbox: message.type, tool: message.message?.tool });
      if (message.type !== "server" || message.message?.type !== "call") return;
      const result = { type: "result", id: message.message.id, result: `ran ${message.message.tool}` };
      for (const heard of listeners.message) heard({ source: inside, data: { type: "send", message: result } });
    },
  };
  return inside;
}

function frame() {
  const loaded = [];
  return {
    contentWindow: sandboxWindow(),
    addEventListener: (_name, heard) => loaded.push(heard),
    remove: () => {},
    load: () => loaded.forEach((heard) => heard()),
  };
}

const Real = globalThis.WebSocket;
globalThis.WebSocket = class extends Real {
  constructor(address) {
    super(address, { headers: { origin } });
  }
};

globalThis.window = { addEventListener: (name, heard) => listeners[name]?.push(heard) };
globalThis.document = { createElement: frame, body: { append: (made) => queueMicrotask(made.load) } };

const asked = {
  identity: async () => (await page("shell/identity.js")).identity(),
  badge: async (message) => report({ state: message.state }),
  reload: async (message) => report({ reload: message.build }),
};

globalThis.chrome = {
  storage: {
    local: {
      get: async (names) => Object.fromEntries([names].flat().filter((name) => name in stored).map((name) => [name, stored[name]])),
      set: async (values) => Object.assign(stored, values),
    },
  },
  runtime: {
    getPlatformInfo: async () => ({ os: "mac" }),
    onMessage: { addListener: () => {} },
    sendMessage: async (message) => {
      const work = asked[message.type];
      if (!work) return { error: `the test shell has no ${message.type}` };
      return { value: (await work(message)) ?? null };
    },
  },
};

process.stdin.on("end", () => process.exit(0));
process.stdin.resume();
setTimeout(() => process.exit(3), LIFETIME_MS);
await page("shell/offscreen.js");
