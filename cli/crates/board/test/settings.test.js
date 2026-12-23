import assert from "node:assert/strict";
import { test } from "node:test";
import { doingOf, hubRow, lineFor, offersOf, rowsOf, sought } from "../page/accountview.js";
import { hush, hushed, todosOf } from "../page/homeview.js";
import { defaultLines, clearLines, mayDefault, runLines } from "../page/modeldefaults.js";
import { nearLimit, stepOf } from "../page/setkit.js";
import { groupsOf, pageAt, readSettings, settingsHash } from "../page/settingspages.js";
import { fullest, inOrder, shortOf, shownOf } from "../page/providers.js";
import { hubAction, ownNotes, asked, busy, ended, serverName, since, stage, stepNames, stepState, tokenAnswer, toolsLine } from "../page/connect.js";
import { rowState } from "../page/mcp.js";
import { toggles } from "../page/permissions.js";

const dialog = (id, kind, fields = {}, status = "pending") => ({ id, kind: "dialog", status, asked: id.length, dialog: { kind, ...fields } });

test("an MCP server is named after its address as the terminal names it", () => {
  assert.equal(serverName("mcp.notion.com/mcp"), "notion");
  assert.equal(serverName("https://api.example.co.uk/v1"), "co");
  assert.equal(serverName("http://localhost:3000/mcp"), "localhost");
  assert.equal(serverName("https://My-Server.io/mcp"), "my_server");
  assert.equal(serverName("https:///mcp"), "mcp");
  assert.equal(serverName("http://127.0.0.1:47961/mcp"), "mcp");
  assert.equal(serverName("  mcp.linear.app/sse?x=1 "), "linear");
});

test("the MCP row runs the console's own command for each sign-in it can carry", () => {
  assert.equal(toolsLine({ address: "mcp.notion.com/mcp", way: "none" }), "/tools add notion https://mcp.notion.com/mcp");
  assert.equal(toolsLine({ address: "http://localhost:3000/mcp", way: "oauth" }), "/tools add localhost http://localhost:3000/mcp oauth");
  assert.equal(toolsLine({ address: "mcp.example.com", way: "variable", variable: " EXAMPLE_TOKEN " }), "/tools add example https://mcp.example.com EXAMPLE_TOKEN");
});

test("a pasted token never goes in the command line and answers only the hidden field the command opens", () => {
  const line = toolsLine({ address: "mcp.example.com", way: "token", token: " sk-live-secret " });
  assert.equal(line, "/tools add example https://mcp.example.com token");
  assert.doesNotMatch(line, /sk-live/);
  assert.equal(toolsLine({ address: "mcp.example.com", way: "token", token: "  " }), null);
  const secret = { phase: "dialog", item: { id: "d1", dialog: { kind: "secret" } } };
  assert.deepEqual(tokenAnswer(secret, " sk-live-secret "), { value: "sk-live-secret" });
  assert.equal(tokenAnswer(secret, ""), null);
  assert.equal(tokenAnswer({ phase: "dialog", item: { id: "d2", dialog: { kind: "text" } } }, "sk"), null);
  assert.equal(tokenAnswer({ phase: "working" }, "sk"), null);
});

test("the MCP row cannot connect without an address or with a token that is no variable name", () => {
  assert.equal(toolsLine({ address: "  ", way: "none" }), null);
  assert.equal(toolsLine({ address: "mcp.example.com/a b", way: "none" }), null);
  assert.equal(toolsLine({ address: "mcp.example.com", way: "variable", variable: "" }), null);
  assert.equal(toolsLine({ address: "mcp.example.com", way: "variable", variable: "sk-live-secret" }), null);
});

test("a run follows only what came after its own command, even when the same command ran before", () => {
  const card = {
    state: "running",
    items: [{ id: "a", kind: "user", text: "/tools" }, { id: "b", kind: "console", text: "old" }, { id: "c", kind: "user", text: "/tools" }, dialog("d", "pick")],
  };
  assert.deepEqual(since(card, "/tools", 1).map((item) => item.id), ["d"]);
  assert.deepEqual(since(card, "/tools", 2), []);
  assert.equal(asked(card, "/tools"), 2);
  assert.equal(busy(card), true);
});

test("a run ends once the console rests after working, or rests having said something", () => {
  const said = [{ kind: "console", text: "Connected" }];
  assert.equal(ended(said, { state: "running" }, true), false);
  assert.equal(ended([], { state: "idle" }, true), true);
  assert.equal(ended([], { state: "idle" }, false), false);
  assert.equal(ended(said, { state: "idle" }, false), true);
});

test("the connect dialog's steps follow the sign-in dialog the console sends", () => {
  assert.deepEqual(stage([dialog("s", "signing")]), { phase: "signing", item: dialog("s", "signing"), step: 0, steps: 2, url: "", code: "", problem: "" });
  const linked = [dialog("s", "signing", { url: "https://sign.in/device", code: "WDJB-MJHT" })];
  assert.equal(stage(linked).step, 0);
  assert.equal(stage(linked, { opened: 1 }).step, 1);
  assert.equal(stage(linked, { opened: 2 }).step, 2);
  assert.equal(stage(linked).steps, 3);
  assert.equal(stage(linked).code, "WDJB-MJHT");
  const unsafe = [dialog("s", "signing", { url: "javascript:alert(1)" })];
  assert.equal(stage(unsafe, { opened: 1 }).url, "");
  assert.equal(stage(unsafe, { opened: 1 }).step, 0);
});

test("the connect dialog shows another dialog as it is, works meanwhile and ends as the console said", () => {
  assert.equal(stage([dialog("k", "secret")]).phase, "dialog");
  assert.equal(stage([dialog("k", "secret", {}, "closed")]).phase, "working");
  assert.deepEqual(stage([{ kind: "console", text: "Connected claude." }], { over: true }), { phase: "done", text: "Connected claude." });
  assert.deepEqual(stage([{ kind: "console", text: "x" }, { kind: "error", text: "the code expired" }], { over: true }), { phase: "failed", text: "the code expired" });
});

test("a command that fails opens a panel titled with it, which the page takes for the failure", () => {
  const panel = dialog("f", "choose", { title: "/tools", body: ["The server does not describe an OAuth sign-in"], choices: ["Back"] });
  assert.deepEqual(stage([panel], { command: "/tools" }), { phase: "failed", text: "The server does not describe an OAuth sign-in", item: panel });
  assert.equal(stage([panel], { command: "/provider" }).phase, "dialog");
});

test("each step is done, now or next, and the last one says connected at the end", () => {
  assert.deepEqual([0, 1, 2].map((index) => stepState(index, 1, false)), ["done", "now", "next"]);
  assert.deepEqual([0, 1].map((index) => stepState(index, 0, true)), ["done", "done"]);
  assert.deepEqual(stepNames(3, false), ["Open the sign-in page", "Enter this code", "Waiting for approval"]);
  assert.deepEqual(stepNames(2, true), ["Open the sign-in page", "Connected"]);
});

test("the MCP row says where its sign-in stands", () => {
  assert.deepEqual(rowState({ phase: "signing", url: "" }, false), { text: "Getting the link…" });
  assert.deepEqual(rowState({ phase: "signing", url: "https://auth" }, false), { link: "https://auth" });
  assert.deepEqual(rowState({ phase: "signing", url: "https://auth" }, true), { text: "Waiting for approval" });
  assert.deepEqual(rowState({ phase: "working" }, false), { text: "Connecting" });
});

test("the permissions are three switches, the person's own accounts needing the sandbox", () => {
  const off = toggles({ providers: true, tools: false, shared: true, sandboxed: false });
  assert.deepEqual(off.map((each) => [each.id, each.on, each.needs]), [
    ["providers", true, true],
    ["tools", false, true],
    ["shared", true, false],
  ]);
  assert.equal(toggles({ sandboxed: true }).some((each) => each.needs), false);
});

test("the AI providers keep one order, the ones it does not know after them as they came", () => {
  const ids = ["compatible", "kiro", "local", "openai", "claude", "grok", "antigravity", "copilot"].map((id) => ({ id }));
  assert.deepEqual(inOrder(ids).map((each) => each.id), ["claude", "openai", "copilot", "antigravity", "grok", "kiro", "compatible", "local"]);
});

test("a provider's row shows the plan window nearest its limit", () => {
  assert.equal(fullest([]), null);
  assert.equal(fullest(undefined), null);
  assert.equal(fullest([{ label: "Session", used: 12 }, { label: "Week", used: 62.4 }, { label: "Fable", used: "x" }]).label, "Week");
});

test("Claude's row shows the weekly limit beside its fullest model limit, and the session only when it is the nearest its limit", () => {
  const windows = (session, week, fable) => [
    { id: "five_hour", label: "Session", used: session },
    { id: "seven_day", label: "Week", used: week },
    { id: "seven_day_sonnet", label: "Week (Sonnet)", used: 1 },
    { id: "seven_day_fable", label: "Week (Fable)", used: fable },
  ];
  const labels = (found) => shownOf(found).map((each) => each.label);
  assert.deepEqual(labels(windows(12, 40, 100)), ["Week", "Week (Fable)"]);
  assert.deepEqual(labels(windows(12, 90, 30)), ["Week", "Week (Fable)"]);
  assert.deepEqual(labels(windows(95, 40, 60)), ["Session", "Week", "Week (Fable)"]);
});

test("a limit's short name is the model it is for, or its period without the length", () => {
  assert.equal(shortOf({ id: "seven_day", label: "Semana" }), "Semana");
  assert.equal(shortOf({ id: "seven_day_fable", label: "Semana (Fable)" }), "Fable");
  assert.equal(shortOf({ id: "five_hour", label: "Sessão (5 h)" }), "Sessão");
});

test("a plan without a weekly limit of its own for a model shows only its fullest window", () => {
  assert.deepEqual(shownOf(undefined), []);
  const plain = [{ id: "primary", label: "Session", used: 12 }, { id: "secondary", label: "Week", used: 62 }];
  assert.deepEqual(shownOf(plain).map((each) => each.label), ["Week"]);
  assert.deepEqual(shownOf([{ id: "seven_day", label: "Week", used: 5 }]).map((each) => each.label), ["Week"]);
});

test("the GitHub row cancels a sign-in under way, disconnects one's own and connects only who may", () => {
  assert.equal(hubAction({ pending: { url: "u" }, connected: true, from: "own" }), "cancel");
  assert.equal(hubAction({ pending: { problem: "no" }, connected: false, own: true }), "connect");
  assert.equal(hubAction({ connected: true, from: "own", own: true }), "disconnect");
  assert.equal(hubAction({ connected: true, from: "server", own: true }), "use");
  assert.equal(hubAction({ connected: false, own: false }), "none");
});

const ALL = { approve: true, drive: true, manage: true };
const pages = (may) => groupsOf(may).map((group) => group.pages.map((page) => page.id));

test("the menu has a part for you and one for everyone, which only an administrator sees", () => {
  assert.deepEqual(pages(ALL), [["home"], ["profile", "accounts", "usage", "apps", "browser"], ["people", "signin", "server", "activity"]]);
  assert.deepEqual(pages({ drive: true }), [["home"], ["profile", "accounts", "usage", "apps", "browser"]]);
  assert.deepEqual(pages({}), [["home"], ["profile", "usage", "apps"]]);
});

test("every address Settings ever had opens the page that holds it now, or the overview", () => {
  const moved = { account: "profile", accounts: "accounts", models: "accounts", connectors: "accounts", server: "server", users: "people", permissions: "people", audit: "activity", activity: "activity", gone: "home", "": "home" };
  for (const [old, now] of Object.entries(moved)) assert.equal(pageAt(ALL, old).id, now, old);
  assert.equal(pageAt({ drive: true }, "audit").id, "home");
  assert.deepEqual(readSettings("#/settings/activity?who=ana"), ["activity"]);
  assert.deepEqual(readSettings("#/settings").map(String), ["undefined"]);
  assert.equal(readSettings("#/settingsx"), null);
  assert.equal(settingsHash({ id: "" }), "#/settings");
  assert.equal(settingsHash({ id: "activity", query: "who=ana" }), "#/settings/activity?who=ana");
});

test("the arrows go around a row of choices and nothing else moves them", () => {
  assert.deepEqual(["ArrowRight", "ArrowUp", "Home", "End", "a"].map((key) => stepOf(key, 0, 3)), [1, 2, 0, 2, -1]);
});

const window = (used) => [{ id: "seven_day", label: "Week", used, resets: null }];
const account = (id, more = {}) => ({ id, label: id, connected: true, from: "own", windows: window(10), ...more });
const now = { may: ALL, allowed: { own: true, providers: true, tools: true, sandboxed: true } };
const todo = (told, more = {}, quiet = []) => todosOf(told, { ...now, ...more }, quiet).map((each) => each.id);

test("the overview says only what the data shows: a broken account, a limit at hand, no passkey, no extension", () => {
  const told = {
    accounts: { accounts: [account("claude", { windows: window(93) }), account("grok", { error: "expired" }), account("openai")] },
    keys: { passkeys: [], owner: false, why: null },
    chrome: { allowed: true, paused: false, browsers: [] },
  };
  assert.deepEqual(todo(told), ["broken:grok", "limit:claude:seven_day:", "passkey", "chrome"]);
  assert.deepEqual(todo(told, {}, ["broken:grok", "limit:claude:seven_day:", "passkey", "chrome"]), ["broken:grok"]);
  assert.deepEqual(todo({}), []);
  assert.equal(nearLimit(89), false);
});

test("nobody is asked for what they cannot do", () => {
  const accounts = { accounts: [account("claude", { from: "server", error: "expired", windows: window(99) })] };
  const operator = { may: { drive: true }, allowed: { own: true, providers: false } };
  assert.deepEqual(todo({ accounts }, operator), []);
  assert.deepEqual(todo({ accounts: { accounts: [] } }, operator), []);
  assert.deepEqual(todo({ accounts: { accounts: [] } }), ["none"]);
  assert.deepEqual(todo({ keys: { passkeys: null } }), []);
  assert.deepEqual(todo({ keys: { passkeys: [], owner: true } }), []);
  assert.deepEqual(todo({ keys: { passkeys: [], why: "no https" } }), []);
  assert.deepEqual(todo({ chrome: { allowed: true, paused: true, browsers: [] } }), []);
  assert.deepEqual(todo({ chrome: { allowed: true, browsers: [{ outdated: true }] } }), ["chrome:old"]);
});

test("what was put off is remembered, and a broken memory is an empty one", () => {
  const kept = {};
  const store = { getItem: (name) => kept[name] ?? null, setItem: (name, value) => (kept[name] = value) };
  hush("passkey", store);
  hush("passkey", store);
  assert.deepEqual(hushed(store), ["passkey"]);
  assert.deepEqual(hushed({ getItem: () => "{" }), []);
});

const own = {
  accounts: [account("openai", { from: "server" }), account("claude"), account("kiro", { connected: false })],
  tools: [{ name: "notion", kind: "mcp", from: "own", address: "mcp.notion.com" }, { name: "linear", kind: "rest", from: "server" }],
  catalog: [{ name: "linear", label: "Linear" }, { name: "github", label: "GitHub" }, { name: "jira", label: "Jira" }],
};
const server = { accounts: [account("openai", { from: "server" })], tools: [{ name: "linear", kind: "rest", from: "server" }], catalog: own.catalog };

test("one list holds a person's own accounts and then everyone's, each once", () => {
  assert.deepEqual(rowsOf({ own, server }).map((row) => row.key), ["own:ai:claude", "own:tool:notion", "server:ai:openai", "server:tool:linear"]);
  assert.deepEqual(rowsOf({ own }).map((row) => row.key), ["own:ai:claude", "own:tool:notion", "server:ai:openai", "server:tool:linear"]);
  assert.deepEqual(rowsOf({ server }).map((row) => row.key), ["server:ai:openai", "server:tool:linear"]);
});

test("a row offers only what its person may do with it", () => {
  const rows = rowsOf({ own, server });
  const can = (at, who) => Object.entries(doingOf(rows[at], rows, who)).filter(([, may]) => may).map(([name]) => name);
  const admin = { manages: true, owns: true, may: { providers: true, tools: true } };
  assert.deepEqual([0, 1, 2, 3].map((at) => can(at, admin)), [["off", "share"], ["off"], ["off", "use"], ["off", "use"]]);
  const operator = { manages: false, owns: true, may: { providers: true, tools: false } };
  assert.deepEqual([0, 2, 3].map((at) => can(at, operator)), [["off"], ["use"], []]);
  assert.deepEqual(can(2, { manages: true, owns: false, may: { providers: true, tools: true } }), ["off"]);
});

test("the search offers what is not connected yet for whoever will use it, GitHub by its own sign-in", () => {
  const both = { providers: true, tools: true };
  const ids = ({ ai, tools }) => [ai.map((each) => each.id), tools.map((each) => `${each.kind}:${each.id}`)];
  assert.deepEqual(ids(offersOf(own, "own", both, true)), [["openai", "kiro"], ["hub:github", "tool:linear", "tool:jira", "mcp:mcp"]]);
  assert.deepEqual(ids(offersOf(server, "server", both)), [[], ["tool:github", "tool:jira", "mcp:mcp"]]);
  assert.deepEqual(ids(offersOf(own, "own", { providers: true, tools: false }, false)), [["openai", "kiro"], []]);
  assert.deepEqual(sought([{ name: "Jira" }, { name: "Linear" }], " LIN"), [{ name: "Linear" }]);
});

test("each account runs the terminal's own command, and GitHub shows while it is connected or signing in", () => {
  assert.equal(lineFor({ kind: "ai", id: "claude" }, "on"), "/provider claude");
  assert.equal(lineFor({ kind: "ai", id: "claude" }, "off"), "/provider claude off");
  assert.equal(lineFor({ kind: "tool", id: "jira" }, "on"), "/tools add jira");
  assert.equal(lineFor({ kind: "tool", id: "jira" }, "off"), "/tools remove jira");
  assert.equal(hubRow({ connected: false }, true), null);
  assert.equal(hubRow({ connected: true, from: "own" }, true).who, "own");
  assert.equal(hubRow({ connected: true, from: "server" }, true).who, "server");
  assert.equal(hubRow({ connected: true, from: "own" }, false).who, "server");
  assert.equal(hubRow({ pending: { url: "u" } }, true).who, "own");
});

test("what the server keeps off is said in a line, and nothing when all is allowed", () => {
  assert.deepEqual(ownNotes({ providers: true, tools: true }), []);
  assert.match(ownNotes({ providers: false, tools: true })[0], /^AI providers: off/);
  assert.match(ownNotes({ providers: true, tools: false })[0], /^Connectors: off/);
  assert.match(ownNotes({ sandboxed: true })[0], /^Off on this server$/);
  assert.match(ownNotes({ sandboxed: false })[0], /sandbox/);
});

test("the choice in the message field becomes everyone task's default by the terminal's own commands", () => {
  const base = { model: "a:one", effort: "low" };
  const chosen = { model: "a:one", effort: "high", base, shared: {}, tiers: { execute: { model: "b:two", effort: "max" }, plan_small: { effort: "medium" }, review: { model: "off" } } };
  assert.deepEqual(defaultLines(chosen), ["/model effort high", "/model execute b:two", "/model execute effort max", "/model review none", "/model plan_small effort medium"]);
  assert.deepEqual(defaultLines({ ...base, base, tiers: {} }), []);
  assert.deepEqual(defaultLines({ model: "b:two", effort: "low", base, tiers: {} }), ["/model execute a:one", "/model b:two"]);
  assert.deepEqual(defaultLines({ model: "b:two", effort: "low", base, shared: { execute: { model: "c:three" } } }), ["/model b:two"]);
  assert.deepEqual(clearLines("review"), ["/model review off", "/model review effort off"]);
  assert.equal(mayDefault({ own: true, providers: false }, ALL), false);
  assert.equal(mayDefault({ own: false }, { drive: true, manage: false }), false);
  assert.equal(mayDefault({ own: false }, ALL), true);
});

test("the commands run one at a time and the first refusal stops them with its reason", async () => {
  const sent = [];
  let card = null;
  const api = async (_method, _root, { text }) => {
    sent.push(text);
    return (card = { state: "idle", items: [{ kind: "user", text }, text.includes("bad") ? { kind: "error", text: "no such model" } : { kind: "console", text: "ok" }] });
  };
  const how = { root: "/api/mine", card: () => card, learned: (told) => (card = told), api, pause: async () => {} };
  await runLines(["/model a", "/model a"], how);
  assert.deepEqual(sent, ["/model a", "/model a"]);
  await assert.rejects(runLines(["/model bad", "/model c"], how), /no such model/);
  assert.equal(sent.length, 3);
});
