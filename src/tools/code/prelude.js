const vm = require("node:vm");
const readline = require("node:readline");

const LOGGED = 2000;
const send = (message) => process.stdout.write(JSON.stringify(message) + "\n");
let tools = [];
let logs = [];
let queue = [];
let flushing = false;
const waiting = [];

const settle = (name, input) =>
  new Promise((resolve) => {
    queue.push({ name, input: input ?? {}, resolve });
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

const log = (...values) => {
  if (logs.length < LOGGED) logs.push(values.map(written).join(" "));
};

const host = {
  settle,
  log,
  tools: () => tools.map(({ name, about }) => ({ name, about })),
  describe: (name) => tools.find((tool) => tool.name === name) ?? null,
};

const context = vm.createContext(
  { __host: host, setTimeout, clearTimeout, setInterval, clearInterval },
  { codeGeneration: { strings: false, wasm: false } },
);

const HELPERS = String.raw`
const __called = (name) => (input) =>
  __host.settle(name, input).then(([ok, text]) => {
    if (!ok) throw new Error(text);
    return text;
  });
const __quote = (value) => "'" + String(value).replaceAll("'", "'\\''") + "'";
const __status = (text) => {
  const found = /^exit status (-?\d+):\n/.exec(text);
  return found ? [Number(found[1]), text.slice(found[0].length)] : [null, text];
};
class Shell {
  constructor(command) {
    this.command = command;
    this.options = {};
    this.lenient = false;
    this.started = null;
  }
  cwd(folder) { this.options.folder = folder; return this; }
  timeout(seconds) { this.options.timeout = seconds; return this; }
  nothrow() { this.lenient = true; return this; }
  run() {
    if (this.started === null) {
      const input = { command: this.command, ...this.options };
      this.started = __host.settle("Bash", input).then(([ok, said]) => {
        const [status, text] = ok ? [0, said] : __status(said);
        if (!ok && !this.lenient) throw new Error(said);
        return { ok, status, text };
      });
    }
    return this.started;
  }
  then(done, failed) {
    return this.run().then((out) => (this.lenient ? out : out.text)).then(done, failed);
  }
  catch(failed) { return this.then(undefined, failed); }
  text() { return this.run().then((out) => out.text); }
  lines() { return this.text().then((text) => text.split("\n").filter((line) => line !== "")); }
  json() { return this.text().then((text) => JSON.parse(text)); }
}
const $ = (strings, ...values) =>
  new Shell(
    typeof strings === "string"
      ? strings
      : strings.reduce((line, part, at) => line + __quote(values[at - 1]) + part),
  );
const log = (...values) => __host.log(...values);
const console = { log, info: log, warn: log, error: log, debug: log };
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const preview = (value, n = 200) => {
  const text = typeof value === "string" ? value : JSON.stringify(value) ?? String(value);
  return text.length <= n ? text : text.slice(0, n) + "... (" + text.length + " characters)";
};
const tools = () => __host.tools();
const describe = (name) => __host.describe(name);
`;

vm.runInContext(HELPERS, context, { filename: "helpers.js" });

const named = (list) => {
  const lines = list
    .filter(({ name }) => /^[A-Za-z_][A-Za-z0-9_]*$/.test(name) && name !== "Bash")
    .map(({ name }) => `globalThis.${name} = __called("${name}");`);
  vm.runInContext(lines.join("\n"), context, { filename: "tools.js" });
};

const failure = (error) => {
  if (error === null || typeof error !== "object") return String(error);
  const name = typeof error.name === "string" ? error.name : "Error";
  const where = /script\.js:(\d+):(\d+)/.exec(String(error.stack ?? ""));
  const line = where ? ` (line ${where[1]})` : "";
  return `${name}: ${error.message}${line}`;
};

async function start(message) {
  tools = message.tools ?? [];
  logs = [];
  named(tools);
  let result = null;
  let error = null;
  try {
    const source = "(async () => {\n" + message.run + "\n})()";
    const value = await vm.runInContext(source, context, { filename: "script.js", lineOffset: -1 });
    result = value === undefined ? null : written(value);
  } catch (thrown) {
    error = failure(thrown);
  }
  queue = [];
  send({ done: { logs, result, error } });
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
