import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";

const NEW_TAB = "chrome://newtab/";
const SESSION = "s";
const RULE = { action: "add", urlPattern: "https://example.com/*", respond: { body: "from the rule" } };

const tabs = new Map();
const groups = new Map();
const attached = new Set();
const patterns = new Map();
const kept = {};
const heard = { event: [], detach: [], removed: [], created: [] };
let count = 0;

const hook = (name) => ({ addListener: (listener) => heard[name].push(listener) });
const tell = (tabId, method, params) => heard.event.forEach((listener) => listener({ tabId }, method, params));

function opened(url) {
  count += 1;
  const tab = { id: count, windowId: 1, index: count, groupId: -1, url, title: "", status: "complete" };
  tabs.set(tab.id, tab);
  return tab;
}

const mainFrame = (tabId) => `main-${tabId}`;

function fits(pattern, url) {
  const parts = pattern.split("*").map((part) => part.replace(/[.+?^${}()|[\]\\]/g, "\\$&"));
  return new RegExp(`^${parts.join(".*")}$`).test(url);
}

function request(tabId, url, resourceType, frameId = mainFrame(tabId)) {
  const asked = (patterns.get(tabId) || []).some((each) => each.requestStage === "Request" && fits(each.urlPattern, url));
  if (!attached.has(tabId) || !asked) return "network";
  return new Promise((done) => {
    paused.set(`${tabId} ${url}`, done);
    tell(tabId, "Fetch.requestPaused", { requestId: `${tabId} ${url}`, request: { url, method: "GET", headers: {} }, resourceType, frameId });
  });
}

const paused = new Map();
const settled = (requestId, how) => {
  paused.get(requestId)(how);
  paused.delete(requestId);
};

const commands = {
  "Page.getFrameTree": (tabId) => ({ frameTree: { frame: { id: mainFrame(tabId) } } }),
  "Fetch.enable": (tabId, params) => patterns.set(tabId, params.patterns),
  "Fetch.disable": (tabId) => patterns.delete(tabId),
  "Fetch.continueRequest": (_tabId, { requestId }) => settled(requestId, "network"),
  "Fetch.fulfillRequest": (_tabId, { requestId, body }) => settled(requestId, atob(body)),
};

async function went(tab, url) {
  tab.status = "loading";
  tab.answer = /^https?:/.test(url) ? await request(tab.id, url, "Document") : "";
  tab.url = url;
  if (attached.has(tab.id)) tell(tab.id, "Page.frameNavigated", { frame: { id: mainFrame(tab.id), url } });
  tab.status = "complete";
}

globalThis.chrome = {
  storage: { session: { get: async (name) => ({ [name]: kept[name] }), set: async (values) => Object.assign(kept, values) } },
  windows: { create: async ({ url }) => ({ id: 1, tabs: [opened(url)] }) },
  tabGroups: {
    get: async (id) => groups.get(id) ?? Promise.reject(new Error("no group")),
    update: async () => {},
  },
  tabs: {
    onRemoved: hook("removed"),
    onCreated: hook("created"),
    get: async (id) => (tabs.has(id) ? { ...tabs.get(id) } : Promise.reject(new Error("no tab"))),
    query: async ({ groupId }) => [...tabs.values()].filter((tab) => tab.groupId === groupId).map((tab) => ({ ...tab })),
    create: async ({ url }) => opened(url),
    update: async (id, { url }) => {
      went(tabs.get(id), url);
    },
    group: async ({ tabIds, groupId = 7 }) => {
      groups.set(groupId, { id: groupId });
      for (const id of tabIds) tabs.get(id).groupId = groupId;
      return groupId;
    },
  },
  debugger: {
    onEvent: hook("event"),
    onDetach: hook("detach"),
    attach: async ({ tabId }) => {
      if (tabs.get(tabId).url.startsWith("chrome://")) throw new Error("Cannot access a chrome:// URL");
      attached.add(tabId);
    },
    sendCommand: async ({ tabId }, method, params) => commands[method]?.(tabId, params) ?? {},
  },
};

await import(pathToFileURL(process.argv[2]).href);

async function call(tool, input) {
  const answer = await globalThis.__logic.call({ tool, session: SESSION, input, sites: ["*"] });
  return { failed: answer.isError, said: answer.content.map((part) => part.text).join("\n") };
}

async function fresh(url) {
  const known = new Set(tabs.keys());
  await call(known.size ? "tabs_create_mcp" : "tabs_context_mcp", { createIfEmpty: true });
  const tab = [...tabs.values()].find((each) => !known.has(each.id));
  if (url !== NEW_TAB) await went(tab, url);
  return tab;
}

async function worked(tool, input) {
  const { failed, said } = await call(tool, input);
  assert.equal(failed, false, said);
  return said;
}

const cases = {
  async "a rule added on an empty tab answers the first page it opens"() {
    for (const url of [NEW_TAB, "about:blank"]) {
      const tab = await fresh(url);
      const said = await worked("network_intercept", { ...RULE, tabId: tab.id });
      assert.match(said, /the first site the tab opens/);
      await worked("navigate", { tabId: tab.id, url: "https://example.com/board" });
      assert.equal(tab.answer, "from the rule", url);
      assert.match(await worked("network_intercept", { action: "list", tabId: tab.id }), /on example\.com, 1 hit\)/);
    }
  },
  async "that rule belongs to the first site and rests on the others"() {
    const tab = await fresh(NEW_TAB);
    await worked("network_intercept", { ...RULE, tabId: tab.id, urlPattern: "https://api.test/*" });
    await worked("navigate", { tabId: tab.id, url: "https://example.com/" });
    assert.equal(tab.answer, "network");
    assert.equal(await request(tab.id, "https://api.test/users", "XHR"), "from the rule");
    await worked("navigate", { tabId: tab.id, url: "https://other.test/" });
    assert.equal(await request(tab.id, "https://api.test/users", "XHR"), "network");
    await worked("navigate", { tabId: tab.id, url: "https://example.com/" });
    assert.equal(await request(tab.id, "https://api.test/users", "XHR"), "from the rule");
  },
  async "a wide rule answers no page of another site but still a frame of its own"() {
    const tab = await fresh(NEW_TAB);
    await worked("network_intercept", { ...RULE, tabId: tab.id, urlPattern: "*" });
    await worked("navigate", { tabId: tab.id, url: "https://example.com/" });
    assert.equal(tab.answer, "from the rule");
    assert.equal(await request(tab.id, "https://other.test/frame", "Document", "child"), "from the rule");
    await worked("navigate", { tabId: tab.id, url: "https://other.test/" });
    assert.equal(tab.answer, "network");
    await worked("navigate", { tabId: tab.id, url: "https://example.com/" });
    assert.equal(tab.answer, "from the rule");
  },
  async "on an empty tab a rule of an earlier site rests and the new one acts"() {
    const tab = await fresh("https://example.com/");
    await worked("network_intercept", { ...RULE, tabId: tab.id, urlPattern: "*", respond: { body: "from the old rule" } });
    await worked("navigate", { tabId: tab.id, url: "about:blank" });
    await worked("network_intercept", { ...RULE, tabId: tab.id, urlPattern: "*" });
    assert.equal(await request(tab.id, "https://api.test/users", "XHR"), "from the rule");
    await worked("navigate", { tabId: tab.id, url: "https://other.test/" });
    assert.equal(tab.answer, "from the rule");
  },
  async "several rules added on a new tab all act"() {
    const tab = await fresh(NEW_TAB);
    await worked("network_intercept", { ...RULE, tabId: tab.id });
    await worked("network_intercept", { ...RULE, tabId: tab.id, urlPattern: "https://api.test/*" });
    await worked("navigate", { tabId: tab.id, url: "https://example.com/" });
    assert.equal(tab.answer, "from the rule");
    assert.equal(await request(tab.id, "https://api.test/users", "XHR"), "from the rule");
  },
  async "a wrong rule is refused and leaves the new tab as it was"() {
    const tab = await fresh(NEW_TAB);
    const { failed, said } = await call("network_intercept", { action: "add", tabId: tab.id, urlPattern: "https://example.com/*" });
    assert.ok(failed && said.includes("exactly one of"), said);
    assert.equal(tab.url, NEW_TAB);
  },
  async "a rule added on a site belongs to that site"() {
    const tab = await fresh("https://example.com/");
    const said = await worked("network_intercept", { ...RULE, tabId: tab.id });
    assert.match(said, /while the tab stays on example\.com/);
    await worked("navigate", { tabId: tab.id, url: "https://example.com/again" });
    assert.equal(tab.answer, "from the rule");
  },
  async "a page of the browser itself is refused and stays open"() {
    const tab = await fresh("chrome://settings/");
    const { failed, said } = await call("network_intercept", { ...RULE, tabId: tab.id });
    assert.ok(failed && said.includes("new tab"), said);
    assert.equal(tab.url, "chrome://settings/");
  },
  async "a tab on its way to a site is not emptied"() {
    const tab = await fresh(NEW_TAB);
    tab.pendingUrl = "https://example.com/";
    const { failed } = await call("network_intercept", { ...RULE, tabId: tab.id });
    assert.ok(failed);
    assert.equal(tab.url, NEW_TAB);
  },
};

let broken = 0;
for (const [name, run] of Object.entries(cases)) {
  try {
    await run();
  } catch (error) {
    broken += 1;
    console.error(`${name}: ${error.message}`);
  }
}
process.exit(broken ? 1 : 0);
