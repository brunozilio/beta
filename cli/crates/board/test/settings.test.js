import assert from "node:assert/strict";
import { test } from "node:test";
import { catalogueOf } from "../page/catalogue.js";
import { fullest, inOrder, shortOf, shownOf } from "../page/providers.js";
import { actionOf, hubAction, ownParts, asked, busy, ended, serverName, since, stage, stepNames, stepState, tokenAnswer, toolsLine, repainted, walkedAway } from "../page/connect.js";
import { ordered, rowState } from "../page/mcp.js";
import { effortsFor, offeredTo, roleLine, titled } from "../page/roles.js";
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

test("a server connected from its row stays first, newest first, above the others", () => {
  const tools = [{ name: "alpha" }, { name: "notion" }, { name: "beta" }, { name: "local" }];
  assert.deepEqual(ordered(tools, ["local", "notion"]).map((tool) => tool.name), ["local", "notion", "alpha", "beta"]);
  assert.deepEqual(ordered(tools, []).map((tool) => tool.name), ["alpha", "notion", "beta", "local"]);
});

test("a provider row offers one action: connect, use mine or disconnect", () => {
  assert.equal(actionOf({ connected: false }, true), "connect");
  assert.equal(actionOf({ connected: true, from: "own" }, true), "disconnect");
  assert.equal(actionOf({ connected: true, from: "server" }, true), "use");
  assert.equal(actionOf({ connected: true, from: "server" }, false), "disconnect");
});

test("my account shows my own AI providers and connectors only where the permissions let me connect them", () => {
  const may = { own: true, providers: true, tools: true, sandboxed: true };
  assert.deepEqual(ownParts(may), [{ part: "providers" }, { part: "connectors" }]);
  const tools = ownParts({ ...may, providers: false });
  assert.match(tools[0].note, /^AI providers: off/);
  assert.deepEqual(tools[1], { part: "connectors" });
  assert.match(ownParts({ ...may, tools: false })[1].note, /^Connectors: off/);
  const neither = ownParts({ ...may, providers: false, tools: false });
  assert.equal(neither.length, 1);
  assert.match(neither[0].note, /^Off on this server$/);
  const unsandboxed = ownParts({ own: true, providers: false, tools: false, sandboxed: false });
  assert.equal(unsandboxed.length, 1);
  assert.match(unsandboxed[0].note, /sandbox/);
  const owner = ownParts({ ...may, own: false });
  assert.equal(owner.length, 1);
  assert.match(owner[0].note, /under Server/);
});

test("Disconnect waits for its confirm when the repaint that shows Confirm takes the pressed button away", () => {
  const seen = [];
  repainted(() => seen.push(walkedAway()));
  repainted(() => repainted(() => seen.push(walkedAway())));
  assert.deepEqual(seen, [false, false]);
  assert.equal(walkedAway(), true);
  assert.throws(() => repainted(() => { throw new Error("broken"); }));
  assert.equal(walkedAway(), true);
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

test("the connectors list every service the server knows, connected or not, then the other tools by whose they are", () => {
  const found = {
    catalog: [{ name: "figma", label: "Figma", mark: "M0 0z" }, { name: "zephyr", label: "Zephyr Scale", mark: "" }],
    tools: [{ name: "figma", kind: "rest", from: "server" }, { name: "notion", kind: "mcp", from: "own", address: "mcp.notion.com/mcp" }, { name: "docs", kind: "mcp", from: "server" }],
  };
  const { known, own, shared } = catalogueOf(found);
  assert.deepEqual(known.map((each) => [each.name, each.connected, each.from]), [["figma", true, "server"], ["zephyr", false, ""]]);
  assert.deepEqual(own.map((each) => each.name), ["notion"]);
  assert.deepEqual(shared.map((each) => each.name), ["docs"]);
  assert.deepEqual(catalogueOf({ tools: [] }), { known: [], own: [], shared: [] });
  assert.equal(actionOf(known[0], true), "use");
  assert.equal(actionOf(known[1], true), "connect");
});

test("GitHub has one row: its connector shows beside the account's row only while it is connected", () => {
  const catalog = [{ name: "github", label: "GitHub", mark: "" }];
  const names = (found, hub) => catalogueOf(found, hub).known.map((each) => each.name);
  assert.deepEqual(names({ catalog }, false), ["github"]);
  assert.deepEqual(names({ catalog }, true), []);
  assert.deepEqual(names({ catalog, tools: [{ name: "github", kind: "rest", from: "own" }] }, true), ["github"]);
});

test("the GitHub row cancels a sign-in under way, disconnects one's own and connects only who may", () => {
  assert.equal(hubAction({ pending: { url: "u" }, connected: true, from: "own" }), "cancel");
  assert.equal(hubAction({ pending: { problem: "no" }, connected: false, own: true }), "connect");
  assert.equal(hubAction({ connected: true, from: "own", own: true }), "disconnect");
  assert.equal(hubAction({ connected: true, from: "server", own: true }), "use");
  assert.equal(hubAction({ connected: false, own: false }), "none");
});

test("each model choice runs the terminal's own command", () => {
  assert.equal(roleLine({ name: "main" }, "model", "claude:claude-opus-5"), "/model claude:claude-opus-5");
  assert.equal(roleLine({ name: "main" }, "effort", "high"), "/model effort high");
  assert.equal(roleLine({ name: "small" }, "effort", "low"), "/model small effort low");
  assert.equal(roleLine({ name: "review" }, "model", "a:one"), "/model review a:one");
  assert.equal(roleLine({ name: "execute" }, "model", ""), "/model execute off");
});

test("every role offers the models of every provider, and all but the main one the default", () => {
  const models = ["a:one", "a:two", "b:three"];
  const values = (rows) => rows.map((row) => [row.value, row.on]);
  assert.deepEqual(values(offeredTo({ name: "main", model: "a:one" }, models)), [["a:one", true], ["a:two", false], ["b:three", false]]);
  assert.deepEqual(values(offeredTo({ name: "review", model: "b:three" }, models)), [["", false], ["a:one", false], ["a:two", false], ["b:three", true]]);
  assert.deepEqual(values(offeredTo({ name: "small", model: "" }, models)), [["", true], ["a:one", false], ["a:two", false], ["b:three", false]]);
});

test("every role takes an effort, and the execute model and a plugin's role may keep their agent's", () => {
  const values = (role) => effortsFor(role).filter((row) => row.on).map((row) => row.value);
  assert.deepEqual(values({ name: "execute", effort: "" }), [""]);
  assert.deepEqual(values({ name: "review", effort: "max" }), ["max"]);
  assert.equal(effortsFor({ name: "small", effort: "low" }).some((row) => !row.value), false);
  assert.equal(roleLine({ name: "review" }, "effort", ""), "/model review effort off");
});

test("a role a plugin adds is titled by its name alone", () => {
  assert.equal(titled({ name: "review" }), "Review model");
  assert.equal(titled({ name: "small" }), "Small model");
});
