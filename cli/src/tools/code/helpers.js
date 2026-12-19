const __settled = (name, input) =>
  __host.settle(name, input ?? {}).then(([ok, text]) => {
    if (!ok) throw new Error(text);
    return text;
  });
const __listed = (text) => text.split("\n").filter((line) => line !== "" && !line.startsWith("... ") && line !== "No files found" && !line.startsWith("No matches for"));
const __more = (text) => /\n\.\.\. \d+ more/.test(text);
const __shapes = {
  Read: (text, input) => {
    const lines = text === "" ? 0 : text.split("\n").length;
    return { type: "text", file: { filePath: input.file_path, content: text, numLines: lines, startLine: 1, totalLines: lines } };
  },
  Glob: (text) => {
    const filenames = __listed(text);
    return { filenames, numFiles: filenames.length, truncated: __more(text) };
  },
  Grep: (text, input) => {
    const mode = input.output_mode ?? "files_with_matches";
    const lines = __listed(text);
    if (mode === "content") return { mode, content: lines.join("\n"), numLines: lines.length };
    if (mode === "count") {
      const numMatches = lines.reduce((total, line) => total + Number(line.slice(line.lastIndexOf(":") + 1) || 0), 0);
      return { mode, content: lines.join("\n"), numFiles: lines.length, numMatches };
    }
    return { mode, filenames: lines, numFiles: lines.length };
  },
  Bash: (text) => ({ stdout: text === "(no output)" ? "" : text, stderr: "", interrupted: false }),
  Write: (text, input) => ({ filePath: input.file_path, content: input.content, said: text }),
  Edit: (text, input) => ({
    filePath: input.file_path,
    oldString: input.old_string,
    newString: input.new_string,
    replaceAll: !!input.replace_all,
    replacements: Number((/Replaced (\d+)/.exec(text) || [0, 0])[1]),
  }),
};
const __tool = (name) => (input) =>
  __settled(name, input).then((text) => (__shapes[name] ? __shapes[name](text, input ?? {}) : text));
const __quote = (value) => "'" + String(value).replaceAll("'", "'\\''") + "'";
const __status = (text) => {
  const found = /^exit status (-?\d+):\n/.exec(text);
  return found ? [Number(found[1]), text.slice(found[0].length)] : [null, text];
};
class ShellError extends Error {
  constructor(out, command) {
    super("`" + String(command ?? "").slice(0, 200) + "` " + (out.error === undefined ? "failed with exit " + out.exitCode : "did not run") + (out.output.trim() === "" ? "" : ":\n" + out.output));
    this.name = "ShellError";
    this.stdout = out.stdout;
    this.stderr = out.stderr;
    this.exitCode = out.exitCode;
  }
}
const __output = (ok, said) => {
  const [code, text] = ok ? [0, said === "(no output)" ? "" : said] : __status(said);
  const failed = ok ? undefined : code === null ? text : undefined;
  const out = {
    stdout: failed === undefined ? text : "",
    stderr: failed === undefined ? "" : failed,
    exitCode: failed === undefined ? code : null,
    truncated: false,
    whole: true,
    text() { return this.stdout; },
    lines() { return this.stdout.split("\n").filter((line) => line !== ""); },
    json() { return JSON.parse(this.stdout); },
    toJSON() { return this.output; },
    toString() { return this.output; },
  };
  if (failed !== undefined) out.error = failed;
  out.output = out.stdout + (out.error ? "[error] " + out.error : "") + (out.exitCode ? "\n[exit " + out.exitCode + "]" : "");
  return out;
};
class ShellPromise {
  constructor(command, ms) {
    this.command = command;
    this.ms = ms;
    this.raising = true;
    this.folder = null;
    this.vars = {};
    this.started = null;
  }
  nothrow() { this.raising = false; return this; }
  throws(on) { this.raising = on !== false; return this; }
  quiet() { return this; }
  timeout(ms) { this.ms = ms; return this; }
  cwd(dir) { this.folder = dir; return this; }
  env(vars) { Object.assign(this.vars, vars); return this; }
  line() {
    const exported = Object.entries(this.vars).map(([key, value]) => "export " + key + "=" + __quote(value) + "; ");
    return exported.join("") + this.command;
  }
  run() {
    if (this.started === null) {
      const input = { command: this.line(), folder: this.folder ?? __host.root };
      if (this.ms !== undefined) input.timeout = this.ms;
      this.started = __host.settle("Bash", input).then(([ok, said]) => {
        const out = __output(ok, said);
        if (out.error !== undefined || (this.raising && out.exitCode !== 0)) throw new ShellError(out, this.command);
        return out;
      });
    }
    return this.started;
  }
  then(done, failed) { return this.run().then(done, failed); }
  catch(failed) { return this.run().catch(failed); }
  finally(after) { return this.run().finally(after); }
  text() { return this.run().then((out) => out.stdout); }
  lines() { return this.run().then((out) => out.lines()); }
  json() { return this.run().then((out) => out.json()); }
}
const $ = (strings, ...values) =>
  typeof strings === "string"
    ? new ShellPromise(strings, values[0])
    : new ShellPromise(strings.raw.reduce((line, part, at) => line + __quote(values[at - 1]) + part), undefined);
$.escape = __quote;
$.ShellError = ShellError;
const __count = (said) => Number((/Replaced (\d+)/.exec(said) || [0, 0])[1]);
const __bytes = (text) => unescape(encodeURIComponent(text)).length;
async function edit(path, old, next, opts) {
  const batch = Array.isArray(old);
  const options = (batch ? next : opts) || {};
  const pairs = batch ? old : [[old, next]];
  try {
    if (batch) {
      const text = await file(path).text();
      for (const [anchor] of pairs) {
        const found = text.split(anchor).length - 1;
        if (found === 0) throw new Error("old text not found in " + path + ": " + anchor.slice(0, 80));
        if (found > 1 && !options.all) throw new Error("old text appears " + found + " times in " + path + "; pass {all: true} or a longer anchor");
      }
    }
    let replacements = 0;
    for (const [anchor, replacement] of pairs) {
      const said = await __settled("Edit", { file_path: path, old_string: anchor, new_string: replacement, replace_all: !!options.all });
      replacements += __count(said);
    }
    return { ok: true, replacements };
  } catch (error) {
    if (options.soft) return { ok: false, replacements: 0, error: error.message };
    throw error;
  }
}
async function write(path, content) {
  await __settled("Write", { file_path: path, content });
  return __bytes(content);
}
function file(path) {
  const whole = () => __settled("Read", { file_path: path });
  return {
    name: path,
    text: whole,
    json: () => whole().then((text) => JSON.parse(text)),
    lines: () => whole().then((text) => text.split("\n")),
    exists: () => whole().then(() => true, () => false),
    slice: (offset = 1, limit) =>
      whole().then((text) => {
        const lines = text.split("\n").slice(offset - 1);
        return (limit === undefined ? lines : lines.slice(0, limit)).join("\n");
      }),
  };
}
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const preview = (value, n = 200) => {
  const text = typeof value === "string" ? value : value && typeof value.output === "string" ? value.output : JSON.stringify(value) ?? String(value);
  return text.length <= n ? text : text.slice(0, n) + "... [" + (text.length - n) + " more characters]";
};
const log = (...values) => __host.log(...values);
const self = globalThis;
var console = {
  log: (...values) => __host.quiet(...values),
  info: (...values) => __host.quiet(...values),
  debug: (...values) => __host.quiet(...values),
  warn: (...values) => __host.quiet(...values),
  error: (...values) => __host.quiet(...values),
  tail: (n = 20) => __host.tail(n),
  buffer: () => __host.tail(Infinity),
  dropped: () => __host.dropped(),
};
const searchTools = async (query, max = 10) => {
  if (!query || !String(query).trim()) return { error: "searchTools needs words to look for" };
  return __host.search(String(query), max);
};
const describeTool = async (name) => __host.describe(name) ?? { error: "there is no tool named " + name };
