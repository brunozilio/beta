import assert from "node:assert/strict";
import { test } from "node:test";
import { registerHooks } from "node:module";
import { fakeDom } from "./fakedom.js";

const app = `data:text/javascript,${encodeURIComponent("export const state = { people: [] }; export const mayOn = () => state.may || {};")}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name, context)) });

fakeDom();
const { fateOf, findingThreads, findingView, reviewComment, reviewOf } = await import("../page/findings.js");
const { threadView } = await import("../page/thread.js");
const { named } = await import("../page/brand.js");
const { h } = await import("../page/dom.js");

const finding = (more = {}) => ({ id: "f1", state: "open", title: "Two at once", detail: "Read before the lock", path: "api/a.ts", side: "new", line: 15, code: "let a;", gone: false, ...more });
const item = (more = {}) => ({ id: "i", kind: "review", opinion: "o", model: "claude:claude-opus-5-6", at: Date.now(), left: 0, skipped: 0, findings: [finding()], ...more });
const comment = (from, text) => ({ id: text, by: { id: "server", name: "server" }, from, text, at: Date.now() });
const thread = (more = {}) => ({ id: "t", rev: 1, sent: 1, comments: [comment("claude:claude-opus-5-6", "Two at once")], ...more });

function shown(given, more = {}) {
  fakeDom();
  named("beta");
  const heard = [];
  const note = (name) => (...said) => heard.push([name, ...said]);
  const view = reviewComment(given, { threads: [], latest: true, running: false, drive: true, busy: false, face: () => h("i"), onFinding: note("finding"), onAll: note("all"), onReveal: note("reveal"), ...more });
  return { view, heard, all: (name) => view.querySelectorAll(name), text: (name) => view.querySelector(name)?.textContent ?? null };
}

test("the model speaks in the conversation like anyone, with each point whole and leading to its line", () => {
  const markup = "<img src=x onerror=alert(1)>";
  const { heard, text, all } = shown(item({ findings: [finding({ title: markup }), finding({ id: "f2" })] }));
  assert.match(text(".fc-who"), /^Opus 5\.6Reviewer/);
  assert.equal(text(".fc-lead"), "I found 2 points in the changes");
  assert.equal(all(".fc-title")[0].textContent, markup);
  assert.equal(all(".fc-detail")[0].textContent, "Read before the lock");
  assert.equal(all(".fc-at")[0].textContent, "a.ts:15");
  all(".fc-at")[0].click();
  assert.deepEqual([heard[0][0], heard[0][1].id], ["reveal", "f1"]);
});

test("whoever drives fixes or ignores one point, or fixes all, and only of the last reading", () => {
  const two = item({ findings: [finding(), finding({ id: "f2" })] });
  const { heard, all, text } = shown(two);
  for (const each of all(".fc-acts")[0].children) each.click();
  assert.equal(text(".fc-foot"), "Fix all 2");
  all(".fc-foot")[0].children[0].click();
  assert.deepEqual(heard.map(([name, one, act]) => [name, one?.id, act]), [["finding", "f1", "fix"], ["finding", "f1", "ignore"], ["all", undefined, undefined]]);
  for (const more of [{ drive: false }, { latest: false }]) assert.equal(shown(two, more).all(".btn").length, 0);
  const busy = shown(two, { busy: true });
  for (const each of busy.all(".btn")) each.click();
  assert.deepEqual(busy.heard, []);
  assert.equal(shown(item()).all(".fc-foot").length, 0);
});

test("an ignored point stays in place with a way back, and one whose code changed cannot be sent", () => {
  const away = shown(item({ findings: [finding({ state: "ignored" })] }));
  assert.deepEqual(away.all(".fc-acts")[0].children.map((each) => each.textContent), ["Ignored", "Undo"]);
  away.all(".btn")[0].click();
  assert.equal(away.heard[0][2], "restore");
  const gone = shown(item({ findings: [finding({ gone: true })] }));
  assert.deepEqual(gone.all(".fc-acts")[0].children.map((each) => each.textContent), ["Changed since", "Ignore"]);
});

test("a point sent is being fixed while the agent works, then shows what the agent answered", () => {
  const sent = finding({ state: "sent", thread: "t" });
  assert.equal(fateOf(finding(), []), "open");
  assert.equal(fateOf(finding({ gone: true }), []), "gone");
  assert.equal(fateOf(sent, []), "sent");
  assert.equal(fateOf(sent, [thread()]), "sent");
  assert.equal(fateOf(sent, [thread()], true), "fixing");
  assert.equal(fateOf(sent, [thread({ sent: 0 })]), "noted");
  const answered = thread({ rev: 2, sent: 2, comments: [...thread().comments, comment("agent", "The caller `checks` it")] });
  assert.equal(fateOf(sent, [answered], true), "answered");
  assert.equal(fateOf(sent, [{ ...answered, resolved: { at: 1 } }]), "resolved");
  const of = (threads, running) => shown(item({ findings: [sent] }), { threads, running });
  assert.match(of([thread()], true).text(".fc-state"), /Fixing…/);
  const kept = of([answered], false);
  assert.match(kept.text(".fc-re"), /^Beta.*The caller checks it$/);
  assert.equal(kept.text(".fc-ok"), null);
  assert.equal(of([{ ...answered, resolved: { at: 1 } }], false).text(".fc-ok"), "Resolved");
  assert.equal(kept.all(".btn").length, 0);
});

test("only a reading of everything that found nothing says there is nothing to fix", () => {
  assert.equal(shown(item({ findings: [] })).text(".fc-lead"), "I found nothing to fix");
  const partial = shown(item({ findings: [], skipped: 1, left: 2 }));
  assert.equal(partial.text(".fc-lead"), "I read only part of the changes");
  assert.deepEqual(partial.all(".fc-state").map((each) => each.textContent), ["2 points fell outside the changes"]);
});

test("a reading kept before the conversation told them is still shown, once", () => {
  const card = { items: [], opinion: { id: "o", state: "done", model: "b:one", skipped: ["big.ts"], findings: [finding()] } };
  const made = reviewOf(card);
  assert.deepEqual([made.id, made.opinion, made.skipped], ["review-o", "o", 1]);
  assert.equal(reviewOf({ ...card, items: [item()] }), null);
  assert.equal(reviewOf({ items: [], opinion: { state: "running" } }), null);
});

test("an open point is a comment on its line, answered there", () => {
  fakeDom();
  const card = { opinion: { id: "o", state: "done", model: "claude:claude-opus-5-6", findings: [finding(), finding({ id: "f2", state: "sent" }), finding({ id: "f3", gone: true })] } };
  const [one, gone, ...rest] = findingThreads(card);
  assert.deepEqual([one.id, one.line, gone.outdated, rest.length], ["finding:f1", 15, true, 0]);
  assert.deepEqual(findingThreads({ opinion: { state: "running" } }), []);
  const heard = [];
  const drafts = new Map([["finding:f1", " Only once "]]);
  const view = findingView(one, { drafts, drive: true, busy: false, onFinding: (...said) => heard.push(said) });
  assert.match(view.textContent, /Opus 5\.6Reviewer.*Two at onceRead before the lock/);
  const [field, fix] = view.querySelector(".fc-acts").children;
  field.value = " Only once ";
  field.dispatchEvent(Object.assign(new Event("keydown", { cancelable: true }), { key: "Enter" }));
  fix.click();
  assert.deepEqual(heard.map(([each, act, text]) => [each.id, act, text]), [["f1", "reply", "Only once"], ["f1", "fix", undefined]]);
  assert.equal(findingView(one, { drafts, drive: false }).querySelectorAll(".btn").length, 0);
});

test("on the line a sent point keeps the model's name and the agent's answer its own", () => {
  fakeDom();
  named("beta");
  const said = thread({ comments: [...thread().comments, comment("agent", "Done")] });
  const drawn = threadView(said, { can: false, me: "ana" });
  assert.equal(drawn.querySelector(".fc-title").textContent, "Two at once");
  const names = drawn.querySelectorAll(".rv-cm-meta").map((each) => each.children[0].textContent);
  assert.deepEqual(names, ["Opus 5.6", "Beta"]);
});

test("each point says whether it is serious when the reader told, and a reading that stopped says after how many rounds", () => {
  const of = (serious) => shown(item({ findings: [finding({ serious })] })).text(".fc-weight");
  assert.deepEqual([of(true), of(false), of(undefined)], ["Serious", "Minor", null]);
  const view = findingView({ id: "finding:f1", finding: finding({ serious: true }), comments: [comment("claude:claude-opus-5-6", "Two at once")] }, { drafts: new Map(), drive: true, onFinding: () => {} });
  assert.equal(view.querySelector(".fc-weight").textContent, "Serious");
  assert.equal(shown(item({ stopped: 6 })).text(".fc-state"), "Stopped after 6 rounds");
});
