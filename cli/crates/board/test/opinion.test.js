import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { fateOf, opinionView, outdated, readerOf, readerPick, waitingOf } from "../page/opinion.js";
import { named } from "../page/brand.js";

const finding = (more = {}) => ({ id: "f1", state: "open", title: "Two at once", detail: "Read before the lock", path: "a.ts", side: "new", line: 15, gone: false, ...more });
const done = (more = {}) => ({ state: "done", model: "grok:grok-4.5", at: Date.now(), cost: 0.12, print: "p", skipped: [], left: 0, findings: [finding()], ...more });

function shown(opinion, more = {}) {
  fakeDom();
  named("beta");
  const heard = [];
  const note = (name) => (...given) => heard.push([name, ...given]);
  const view = opinionView({ card: { state: "idle" }, opinion, print: "p", readers: ["grok:grok-4.5", "openai:gpt-5"], reader: "grok:grok-4.5", drive: true, busy: false, threads: [], onAsk: note("ask"), onStop: note("stop"), pick: readerPick(note("pick")), onFinding: note("finding"), onReveal: note("reveal"), ...more });
  const text = (name) => view?.querySelector(name)?.textContent ?? null;
  return { view, heard, text, all: (name) => view.querySelectorAll(name) };
}

test("whoever drives asks another model by name and may choose which, and nobody is offered what is not there", () => {
  const { heard, text, all } = shown(null);
  assert.match(text(".rv-op-go"), /Second opinion.*grok-4\.5/);
  all(".rv-op-go")[0].click();
  all(".rv-op-pick")[0].click();
  assert.deepEqual(heard.map(([name, value]) => [name, typeof value === "string" ? value : ""]), [["ask", "grok:grok-4.5"], ["pick", ""]]);
  assert.equal(shown(null, { drive: false }).view, null);
  assert.equal(shown(null, { readers: [], reader: "" }).view, null);
  assert.equal(shown(null, { readers: ["grok:grok-4.5"] }).all(".rv-op-pick").length, 0);
});

test("asking waits for the agent and for the request before it", () => {
  for (const more of [{ card: { state: "running" } }, { busy: true }]) {
    const { heard, all } = shown(null, more);
    all(".rv-op-go")[0].click();
    assert.deepEqual(heard, []);
    assert.equal(all(".rv-op-go")[0].getAttribute("aria-disabled"), "true");
    assert.equal(all(".rv-op-go")[0].getAttribute("data-tip"), more.busy ? null : "Wait for the agent to finish");
  }
});

test("a reading in the middle says so and only whoever drives stops it", () => {
  const running = { state: "running", model: "grok:grok-4.5", at: Date.now() };
  const { heard, text, all } = shown(running);
  assert.match(text(".rv-op-reading"), /Reading the changes…/);
  all(".btn")[0].click();
  assert.deepEqual(heard, [["stop"]]);
  assert.equal(shown(running, { drive: false }).all(".btn").length, 0);
});

test("only a reading of everything that found nothing says it does not disagree, and unread files are told", () => {
  assert.equal(shown(done({ findings: [] })).text(".rv-op-said"), "No disagreement");
  assert.equal(shown(done()).text(".rv-op-said"), null);
  const partial = shown(done({ findings: [], skipped: ["c.ts"] }));
  assert.equal(partial.text(".rv-op-said"), null);
  assert.equal(partial.text(".rv-op-note"), "1 file too big to read");
});

test("a reading the review model did by itself goes by the model's name, and one a person asked for is a second opinion", () => {
  const server = { by: { id: "server", name: "server" }, model: "openai:gpt-5.4" };
  for (const more of [{}, { state: "running" }, { state: "failed", error: "no key" }]) {
    const { view, text } = shown(done({ ...server, ...more }));
    assert.equal(view.children[0].textContent, "gpt-5.4");
    assert.equal(view.children[0].children.length, 2);
    assert.equal(view.getAttribute("aria-label"), "gpt-5.4");
    assert.doesNotMatch(text(".rv-op-meta"), /gpt/);
  }
  for (const by of [undefined, { id: "ana", name: "Ana" }]) {
    const { view, text } = shown(done({ ...server, by }));
    assert.equal(view.children[0].textContent, "Second opinion");
    assert.match(text(".rv-op-meta"), /gpt-5\.4/);
  }
});

test("each finding's own button steps back once two of them wait", () => {
  const fix = (...findings) => shown(done({ findings })).all(".rv-op-row").map((row) => row.children[0].classList.contains("ghost"));
  assert.deepEqual(fix(finding()), [false]);
  assert.deepEqual(fix(finding(), finding({ id: "f2" })), [true, true]);
  assert.deepEqual(fix(finding(), finding({ id: "f2", state: "sent" })), [false]);
  assert.deepEqual(waitingOf(done({ findings: [finding(), finding({ gone: true }), finding({ state: "ignored" })] })).length, 1);
  assert.deepEqual(waitingOf({ state: "running" }), []);
});

test("points left out are said and never read as an agreement", () => {
  const { text } = shown(done({ findings: [], left: 2 }));
  assert.equal(text(".rv-op-said"), null);
  assert.equal(text(".rv-op-note"), "2 points fell outside the changes");
  assert.equal(shown(done({ left: 2 })).text(".rv-op-note"), null);
});

test("a finding is plain text that leads to its line, and is sent or put away only by whoever drives", () => {
  const markup = "<img src=x onerror=alert(1)>";
  const { heard, text, all } = shown(done({ findings: [finding({ title: markup })] }));
  assert.ok(text(".rv-op-find").startsWith(markup));
  assert.equal(text(".rv-op-at"), "a.ts:15");
  all(".rv-op-find")[0].click();
  const [fix, ignore] = all(".rv-op-row")[0].children;
  assert.equal(fix.textContent, "Ask Beta to fix");
  fix.click();
  ignore.click();
  assert.deepEqual(heard.map(([name, found, act]) => [name, found.id, act]), [["reveal", "f1", undefined], ["finding", "f1", "fix"], ["finding", "f1", "ignore"]]);
  const watching = shown(done(), { drive: false });
  assert.equal(watching.all(".rv-op-find").length, 1);
  assert.equal(watching.all(".btn").length, 0);
});

test("a sent finding follows its note, an ignored one leaves the list", () => {
  const sent = finding({ state: "sent", thread: "t" });
  assert.equal(fateOf(finding(), []), "");
  assert.equal(fateOf(sent, []), "Sent");
  assert.equal(fateOf(sent, [{ id: "t", rev: 1, sent: 1 }]), "Sent");
  assert.equal(fateOf(sent, [{ id: "t", rev: 1, sent: 0 }]), "In the notes");
  assert.equal(fateOf(sent, [{ id: "t", rev: 1, sent: 1, resolved: { at: 1 } }]), "Resolved");
  const { text, all } = shown(done({ findings: [sent, finding({ id: "f2", state: "ignored" })] }));
  assert.equal(all(".rv-op-find").length, 1);
  assert.equal(all(".rv-op-row").length, 0);
  assert.equal(text(".rv-op-note"), null);
});

test("changes that moved on mark it outdated, claim no agreement and offer to ask again", () => {
  const opinion = done({ findings: [finding({ gone: true })] });
  assert.equal(outdated(opinion, "p"), false);
  assert.equal(outdated(opinion, ""), false);
  assert.equal(outdated(opinion, "other"), true);
  const { text, all } = shown(opinion, { print: "other" });
  assert.equal(text(".rv-stale"), "Outdated");
  assert.equal(text(".rv-op-said"), null);
  assert.match(text(".rv-op-go"), /Ask again/);
  assert.deepEqual(all(".rv-op-row")[0].children.map((each) => each.textContent), ["Changed since", "Ignore"]);
  assert.equal(shown(done()).all(".rv-op-go").length, 0);
});

test("a failure says why and offers to ask again", () => {
  const { text } = shown({ state: "failed", model: "grok:grok-4.5", at: Date.now(), error: "sign in first" });
  assert.equal(text(".rv-op-error"), "sign in first");
  assert.match(text(".rv-op-go"), /Try again/);
});

test("the model chosen before reads again only while it is still offered", () => {
  assert.equal(readerOf(["a", "b"], "b"), "b");
  assert.equal(readerOf(["a", "b"], "gone"), "a");
  assert.equal(readerOf([], "a"), "");
});
