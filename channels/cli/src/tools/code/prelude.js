const vm = require("node:vm");
const readline = require("node:readline");
const { AsyncLocalStorage } = require("node:async_hooks");
const scripts = new AsyncLocalStorage();

const LOGGED = 2000;
const QUIET = 5000;
const send = (message) => process.stdout.write(JSON.stringify(message) + "\n");
let tools = [];
let stray = [];
let quiet = [];
let dropped = 0;
let queue = [];
let flushing = false;
const waiting = [];

const settle = (name, input) =>
  new Promise((resolve) => {
    queue.push({ name, input, resolve });
    if (!flushing) {
      flushing = true;
      setImmediate(flush);
    }
  });

function flush() {
  flushing = false;
  const batch = queue;
  queue = [];
  if (batch.length === 0) return;
  waiting.push(batch);
  send({ calls: batch.map(({ name, input }) => ({ name, input })) });
}

const written = (value) => {
  if (typeof value === "string") return value;
  try {
    return JSON.stringify(value, null, 2) ?? String(value);
  } catch {
    return String(value);
  }
};

const typed = (schema) => {
  if (!schema || typeof schema !== "object") return "unknown";
  if (Array.isArray(schema.enum)) return schema.enum.map((each) => JSON.stringify(each)).join(" | ");
  if (schema.type === "array") return typed(schema.items) + "[]";
  if (schema.type === "integer" || schema.type === "number") return "number";
  if (schema.type === "object" || schema.properties) {
    const required = schema.required ?? [];
    const fields = Object.entries(schema.properties ?? {}).map(([key, value]) => {
      const name = /^[A-Za-z_$][\w$]*$/.test(key) ? key : JSON.stringify(key);
      return name + (required.includes(key) ? "" : "?") + ": " + typed(value);
    });
    return "{" + fields.join(", ") + "}";
  }
  return schema.type ?? "unknown";
};
const about = (text) => String(text ?? "").split(/(?<=\.)\s/)[0];

const host = {
  root: process.cwd(),
  settle,
  log: (...values) => {
    const logs = scripts.getStore() ?? stray;
    if (logs.length < LOGGED) logs.push(values.map(written).join(" "));
  },
  quiet: (...values) => {
    quiet.push(values.map(written).join(" "));
    if (quiet.length > QUIET) {
      quiet.shift();
      dropped += 1;
    }
  },
  tail: (n) => quiet.slice(-n).join("\n"),
  dropped: () => dropped,
  search: (query, max) => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    const scored = tools
      .map((tool) => {
        const text = (tool.name + " " + tool.about).toLowerCase();
        return [words.filter((word) => text.includes(word)).length, tool];
      })
      .filter(([score]) => score > 0)
      .sort((a, b) => b[0] - a[0])
      .slice(0, max);
    return scored.map(([, tool]) => ({ name: tool.name, about: about(tool.about), input: typed(tool.input) }));
  },
  describe: (name) => {
    const tool = tools.find((each) => each.name === name);
    return tool ? { name: tool.name, description: tool.about, inputSchema: tool.input } : null;
  },
};

const context = vm.createContext(
  { __host: host, setTimeout, clearTimeout, setInterval, clearInterval, atob, btoa },
  { codeGeneration: { strings: false, wasm: false } },
);
vm.runInContext(HELPERS, context, { filename: "helpers.js" });
const PLAIN = vm.runInContext("Object.prototype", context);
const GLOBALS = ["$", "edit", "write", "file", "sleep", "preview", "log", "self", "console", "searchTools", "describeTool", "ShellError", "ShellPromise"];

const named = (list) => {
  const lines = list
    .filter(({ name }) => /^[A-Za-z_$][\w$]*$/.test(name))
    .map(({ name }) => `globalThis[${JSON.stringify(name)}] = __tool(${JSON.stringify(name)});`);
  vm.runInContext(lines.join("\n"), context, { filename: "tools.js" });
};

const failure = (error, code) => {
  if (error === null || typeof error !== "object") return String(error);
  const name = typeof error.name === "string" ? error.name : "Error";
  const stack = String(error.stack ?? "");
  const where = /script\.js:(\d+)/.exec(stack);
  const line = where ? ` (line ${where[1]})` : "";
  const written = where && /^script\.js:\d+\n/.test(stack) ? String(code ?? "").split("\n")[where[1] - 1] : undefined;
  const pointed = written === undefined ? "" : `\n${written.slice(0, 300)}`;
  return `${name}: ${error.message}${line}${pointed}`;
};

const settled = async (value) => {
  const resolved = await value;
  if (Array.isArray(resolved)) return Promise.all(resolved.map((each) => Promise.resolve(each)));
  if (resolved && typeof resolved === "object" && Object.getPrototypeOf(resolved) === PLAIN) {
    const entries = await Promise.all(Object.entries(resolved).map(async ([key, each]) => [key, await each]));
    return Object.fromEntries(entries);
  }
  return resolved;
};

async function start(message) {
  tools = message.tools ?? [];
  const logs = [];
  named(tools);
  let result = null;
  let error = null;
  try {
    const reserved = GLOBALS.concat(tools.map(({ name }) => name));
    const source = "(async () => {\n" + SHAPE(message.run, reserved) + "\n})()";
    const value = await scripts.run(logs, () =>
      settled(vm.runInContext(source, context, { filename: "script.js", lineOffset: -1 })),
    );
    result = value === undefined ? null : written(value);
  } catch (thrown) {
    error = failure(thrown, message.run);
  }
  send({ done: { id: message.id, logs, result, error } });
}

process.on("unhandledRejection", () => {});
readline.createInterface({ input: process.stdin }).on("line", (line) => {
  const message = JSON.parse(line);
  if (message.run !== undefined) {
    start(message);
    return;
  }
  const batch = waiting.shift() ?? [];
  batch.forEach(({ resolve }, at) => {
    const answer = message.results?.[at] ?? { ok: false, text: "the call got no answer" };
    resolve([answer.ok, answer.text]);
  });
});
send({ ready: true });
