const vm = require("node:vm");
const readline = require("node:readline");
const { AsyncLocalStorage } = require("node:async_hooks");
const scripts = new AsyncLocalStorage();

const LOGGED = 2000;
const QUIET = 5000;
const output = process.stdout;
const send = (message) => output.write(JSON.stringify(message) + "\n");
let tools = [];
let stray = [];
let quiet = [];
let dropped = 0;
let queue = [];
let flushing = false;
let ticket = 0;
const waiting = [];
const timers = new Map();
const running = new Map();

const settle = (name, input, answer) => {
  if (typeof answer !== "function") return;
  let parsed = {};
  try {
    parsed = JSON.parse(input);
  } catch {}
  queue.push({ name, input: parsed, answer });
  if (!flushing) {
    flushing = true;
    setImmediate(flush);
  }
};

function flush() {
  flushing = false;
  const batch = queue;
  queue = [];
  if (batch.length === 0) return;
  waiting.push(batch);
  send({ calls: batch.map(({ name, input }) => ({ name, input })) });
}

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

const search = (query, max) => {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const scored = tools
    .map((tool) => {
      const text = (tool.name + " " + tool.about).toLowerCase();
      return [words.filter((word) => text.includes(word)).length, tool];
    })
    .filter(([score]) => score > 0)
    .sort((a, b) => b[0] - a[0])
    .slice(0, max);
  return JSON.stringify(scored.map(([, tool]) => ({ name: tool.name, about: about(tool.about), input: typed(tool.input) })));
};

const describe = (name) => {
  const tool = tools.find((each) => each.name === name);
  return JSON.stringify(tool ? { name: tool.name, description: tool.about, inputSchema: tool.input } : null);
};

const timed = (fire, ms, again) => {
  if (typeof fire !== "function") return null;
  ticket += 1;
  const id = ticket;
  const once = () => {
    timers.delete(id);
    fire();
  };
  timers.set(id, again ? setInterval(() => fire(), ms) : setTimeout(once, ms));
  return id;
};

const failure = (name, message, stack, code) => {
  if (name === null) return message;
  const where = /script\.js:(\d+)/.exec(stack);
  const line = where ? ` (line ${where[1]})` : "";
  const written = where && /^script\.js:\d+\n/.test(stack) ? String(code ?? "").split("\n")[where[1] - 1] : undefined;
  const pointed = written === undefined ? "" : `\n${written.slice(0, 300)}`;
  return `${name}: ${message}${line}${pointed}`;
};

const ended = (id, result, error) => {
  const script = running.get(id);
  if (script === undefined) return;
  running.delete(id);
  send({ done: { id, logs: script.logs, result, error } });
};

const ops = {
  settle: (name, input, answer) => settle(String(name), String(input), answer),
  log: (text) => {
    const logs = scripts.getStore() ?? stray;
    if (logs.length < LOGGED) logs.push(String(text));
  },
  quiet: (text) => {
    quiet.push(String(text));
    if (quiet.length > QUIET) {
      quiet.shift();
      dropped += 1;
    }
  },
  tail: (n) => quiet.slice(-n).join("\n"),
  dropped: () => dropped,
  search: (query, max) => search(String(query), max),
  describe: (name) => describe(String(name)),
  timeout: (ms, fire) => timed(fire, Number(ms), false),
  interval: (ms, fire) => timed(fire, Number(ms), true),
  clear: (id) => {
    clearTimeout(timers.get(id));
    timers.delete(id);
  },
  atob: (data) => atob(String(data)),
  btoa: (data) => btoa(String(data)),
  done: (id, result) => ended(id, result === null ? null : String(result), null),
  failed: (id, name, message, stack) => {
    const script = running.get(id);
    const code = script === undefined ? "" : script.code;
    ended(id, null, failure(name === null ? null : String(name), String(message), String(stack), code));
  },
};

const call = (op, ...args) => {
  try {
    const each = Object.hasOwn(ops, op) ? ops[op] : null;
    const answer = each === null ? null : each(...args);
    return answer === undefined || answer === null || typeof answer !== "object" ? answer : null;
  } catch {
    return null;
  }
};

const context = vm.createContext({}, { codeGeneration: { strings: false, wasm: false } });
const finish = vm.runInContext(CONTEXT, context, { filename: "context.js" })(call, process.cwd());
vm.runInContext(HELPERS, context, { filename: "helpers.js" });
const GLOBALS = ["$", "edit", "write", "file", "sleep", "preview", "log", "self", "console", "searchTools", "describeTool", "ShellError", "ShellPromise"];

const named = (list) => {
  const lines = list
    .filter(({ name }) => /^[A-Za-z_$][\w$]*$/.test(name))
    .map(({ name }) => `globalThis[${JSON.stringify(name)}] = __tool(${JSON.stringify(name)});`);
  vm.runInContext(lines.join("\n"), context, { filename: "tools.js" });
};

function start(message) {
  tools = message.tools ?? [];
  const id = message.id;
  running.set(id, { logs: [], code: message.run });
  named(tools);
  let source;
  try {
    const reserved = GLOBALS.concat(tools.map(({ name }) => name));
    source = "(async () => {\n" + SHAPE(message.run, reserved) + "\n})()";
  } catch (thrown) {
    ended(id, null, `${thrown.name}: ${thrown.message}`);
    return;
  }
  scripts.run(running.get(id).logs, () => {
    let value;
    try {
      value = vm.runInContext(source, context, { filename: "script.js", lineOffset: -1 });
    } catch (thrown) {
      if (thrown instanceof Object) ended(id, null, failure(thrown.name, thrown.message, String(thrown.stack ?? ""), message.run));
      else finish(id, thrown, true);
      return;
    }
    finish(id, value, false);
  });
}

process.on("unhandledRejection", () => {});
readline.createInterface({ input: process.stdin }).on("line", (line) => {
  const message = JSON.parse(line);
  if (message.run !== undefined) {
    start(message);
    return;
  }
  const batch = waiting.shift() ?? [];
  batch.forEach(({ answer }, at) => {
    const given = message.results?.[at] ?? { ok: false, text: "the call got no answer" };
    answer(given.ok === true, String(given.text));
  });
});
send({ ready: true });
