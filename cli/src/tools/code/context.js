(function (call, root) {
  "use strict";
  const PLAIN = Object.prototype;
  const written = (value) => {
    if (typeof value === "string") return value;
    try {
      return JSON.stringify(value, null, 2) ?? String(value);
    } catch {
      return String(value);
    }
  };
  const joined = (values) => values.map(written).join(" ");
  const parsed = (text) => (typeof text === "string" ? JSON.parse(text) : null);
  const timer = (kind) => (fire, ms, ...args) => {
    if (typeof fire !== "function") throw new TypeError("the callback must be a function");
    return call(kind, Number(ms) || 0, () => fire(...args));
  };
  const clear = (id) => {
    call("clear", Number(id));
  };
  globalThis.__host = {
    root,
    settle: (name, input) =>
      new Promise((resolve) => {
        const text = JSON.stringify(input ?? {});
        call("settle", String(name), typeof text === "string" ? text : "{}", (ok, said) => resolve([ok, said]));
      }),
    log: (...values) => {
      call("log", joined(values));
    },
    quiet: (...values) => {
      call("quiet", joined(values));
    },
    tail: (n) => call("tail", Number(n)),
    dropped: () => call("dropped"),
    search: (query, max) => parsed(call("search", String(query), Number(max))),
    describe: (name) => parsed(call("describe", String(name))),
  };
  globalThis.setTimeout = timer("timeout");
  globalThis.setInterval = timer("interval");
  globalThis.clearTimeout = clear;
  globalThis.clearInterval = clear;
  globalThis.atob = (data) => {
    const decoded = call("atob", String(data));
    if (typeof decoded !== "string") throw new Error("InvalidCharacterError: the string to decode is not valid base64");
    return decoded;
  };
  globalThis.btoa = (data) => {
    const encoded = call("btoa", String(data));
    if (typeof encoded !== "string") throw new Error("InvalidCharacterError: the string to encode holds a character past U+00FF");
    return encoded;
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
  const failed = (id, error) => {
    try {
      if (error === null || typeof error !== "object") return call("failed", id, null, String(error), "");
      const name = typeof error.name === "string" ? error.name : "Error";
      return call("failed", id, name, String(error.message), String(error.stack ?? ""));
    } catch {
      return call("failed", id, null, "the script threw a value that cannot be shown", "");
    }
  };
  const finish = (id, value, thrown) => {
    if (thrown) {
      failed(id, value);
      return;
    }
    settled(value).then(
      (result) => {
        try {
          call("done", id, result === undefined ? null : written(result));
        } catch (error) {
          failed(id, error);
        }
      },
      (error) => failed(id, error),
    );
  };
  return finish;
})
