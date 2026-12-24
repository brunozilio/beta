import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { againWith, askedOnce, keepAgain, offeredTo, opinionView, outdated, readerOf, readerPick, waitingOf } from "../page/opinion.js";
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

test("a reading the review model did by itself goes by the model's name, and one a person asked for is a second opinion", () => {
  const server = { by: { id: "server", name: "server" }, model: "openai:gpt-5.4" };
  for (const more of [{}, { state: "running" }, { state: "failed", error: "no key" }]) {
    const { view, text } = shown(done({ ...server, ...more }), { print: "other" });
    assert.match(view.children[0].textContent, /^gpt-5\.4/);
    assert.equal(view.getAttribute("aria-label"), "gpt-5.4");
    assert.doesNotMatch(text(".rv-op-meta"), /gpt/);
  }
  for (const by of [undefined, { id: "ana", name: "Ana" }]) {
    const { view, text } = shown(done({ ...server, by }), { print: "other" });
    assert.match(view.children[0].textContent, /^Second opinion/);
    assert.match(text(".rv-op-meta"), /gpt-5\.4/);
  }
});

test("a failure says why and offers to ask again", () => {
  const { heard, text, all } = shown({ state: "failed", model: "grok:grok-4.5", at: Date.now(), error: "sign in first" }, { again: "openai:gpt-5" });
  assert.equal(text(".rv-op-error"), "sign in first");
  assert.match(text(".rv-op-go"), /Try again.*gpt-5/);
  all(".rv-op-go")[0].click();
  assert.deepEqual(heard, [["ask", "openai:gpt-5"]]);
});

test("trying again takes the model chosen last: the arrow's, then the review model where it was the one reading, else the one that failed", () => {
  globalThis.localStorage = { getItem: () => null };
  const failed = (more = {}) => ({ id: "o1", state: "failed", model: "kiro:glm-5", by: { id: "server" }, ...more });
  const card = (review, opinion = failed()) => ({ opinion, tiers: review ? { review: { model: review } } : {} });
  const doc = (more = {}) => ({ diff: "x", readers: ["kiro:glm-5", "grok:grok-4.5"], ...more });
  assert.equal(againWith(card("openai:gpt-5"), doc()), "openai:gpt-5");
  assert.equal(againWith(card("kiro:glm-5"), doc()), "kiro:glm-5");
  for (const none of ["", "off"]) assert.equal(againWith(card(none), doc()), "kiro:glm-5");
  const asked = failed({ by: { id: "ana" } });
  assert.equal(againWith(card("openai:gpt-5", asked), doc()), "kiro:glm-5");
  assert.equal(againWith(card("openai:gpt-5", { ...asked, review: true }), doc()), "openai:gpt-5");
  const gone = failed({ model: "a:gone", by: { id: "ana" } });
  assert.equal(againWith(card("", gone), doc()), "");
  assert.equal(againWith(card("off", failed({ model: "a:wrote" })), doc()), "");
  const unread = () => doc({ diff: null, readers: [] });
  for (const none of ["", "off"]) assert.equal(againWith(card(none), unread()), "");
  assert.equal(againWith(card("kiro:glm-5"), unread()), "kiro:glm-5");
  const picked = doc();
  keepAgain(card("kiro:glm-5"), picked, "grok:grok-4.5");
  assert.equal(againWith(card("kiro:glm-5"), picked), "grok:grok-4.5");
  assert.equal(againWith(card("openai:gpt-5"), picked), "openai:gpt-5");
  assert.equal(againWith(card("kiro:glm-5"), picked), "kiro:glm-5");
  keepAgain(card("kiro:glm-5"), picked, "grok:grok-4.5");
  assert.equal(againWith(card("kiro:glm-5", failed({ id: "o2" })), picked), "kiro:glm-5");
});

test("the model picked with the arrow is forgotten once it may no longer read, and the review model that wrote the task is not", () => {
  const opinion = { id: "o1", state: "failed", model: "kiro:glm-5", by: { id: "ana" } };
  const picked = (review, model) => {
    const card = { opinion, tiers: { review: { model: review } } };
    const doc = { diff: "x", readers: ["kiro:glm-5", "grok:grok-4.5"] };
    keepAgain(card, doc, model);
    assert.equal(againWith(card, doc), model);
    return (readers) => againWith(card, Object.assign(doc, { readers }));
  };
  const other = picked("off", "grok:grok-4.5");
  assert.equal(other(["kiro:glm-5"]), "kiro:glm-5");
  assert.equal(other(["kiro:glm-5", "grok:grok-4.5"]), "kiro:glm-5");
  assert.equal(picked("off", "grok:grok-4.5")(["openai:gpt-5"]), "");
  assert.equal(picked("a:wrote", "a:wrote")(["kiro:glm-5"]), "a:wrote");
});

test("a failed reading may go to the review model that wrote the task or to the only other one, and back", () => {
  globalThis.localStorage = { getItem: () => null };
  const opinion = { id: "o1", state: "failed", model: "a:wrote", by: { id: "server" }, error: "busy" };
  const card = { state: "idle", opinion, tiers: { review: { model: "a:wrote" } } };
  const doc = { diff: "x", readers: ["grok:grok-4.5"] };
  const seen = () => shown(opinion, { readers: offeredTo(card, doc), again: againWith(card, doc) });
  assert.deepEqual(offeredTo(card, doc), ["grok:grok-4.5", "a:wrote"]);
  assert.match(seen().text(".rv-op-go"), /Try again.*wrote/);
  assert.equal(seen().all(".rv-op-pick").length, 1);
  keepAgain(card, doc, "grok:grok-4.5");
  assert.match(seen().text(".rv-op-go"), /Try again.*grok-4\.5/);
  assert.equal(seen().all(".rv-op-pick").length, 1);
  assert.deepEqual(offeredTo({ ...card, opinion: { ...opinion, state: "done" } }, doc), doc.readers);
  assert.deepEqual(offeredTo({ ...card, tiers: { review: { model: "off" } } }, doc), doc.readers);
});

test("a review model the server no longer takes is neither tried again nor offered", () => {
  for (const model of ["kiro:auto", "local:qwen"]) {
    const opinion = { id: "o1", state: "failed", model, by: { id: "server" } };
    const card = { opinion, tiers: { review: { model } } };
    for (const doc of [{ diff: null, readers: [] }, { diff: "x", readers: ["grok:grok-4.5"] }]) {
      assert.equal(againWith(card, doc), "");
      assert.deepEqual(offeredTo(card, doc), doc.readers);
    }
  }
});

test("a reading asked from one button holds the other until it is answered, refused or not", async () => {
  const doc = {};
  const heard = [];
  const answers = [];
  const ask = (name) => askedOnce(doc, () => heard.push(`${name} painted ${doc.asked}`), () => (heard.push(name), new Promise((...ends) => answers.push(ends))));
  const step = ask("step");
  assert.equal(await ask("column"), null);
  assert.deepEqual(heard, ["step painted true", "step"]);
  answers[0][0]("read");
  assert.equal(await step, "read");
  const column = ask("column");
  assert.equal(await ask("step"), null);
  answers[1][1](new Error("refused"));
  await assert.rejects(column, /refused/);
  assert.equal(doc.asked, false);
  assert.deepEqual(heard.slice(2), ["column painted true", "column"]);
});

test("when the model that failed may not read again, another is asked by name and never as another try", () => {
  const { heard, text, all } = shown({ state: "failed", model: "a:wrote", at: Date.now(), error: "busy" }, { again: "" });
  assert.match(text(".rv-op-go"), /Second opinion.*grok-4\.5/);
  all(".rv-op-go")[0].click();
  assert.deepEqual(heard, [["ask", "grok:grok-4.5"]]);
});

test("the model chosen before reads again only while it is still offered", () => {
  assert.equal(readerOf(["a", "b"], "b"), "b");
  assert.equal(readerOf(["a", "b"], "gone"), "a");
  assert.equal(readerOf([], "a"), "");
});

test("what was read is told in the conversation, so its column says only what changed since", () => {
  assert.equal(shown(done()).view, null);
  assert.equal(shown(done({ findings: [] })).view, null);
  assert.equal(outdated(done(), "p"), false);
  assert.equal(outdated(done(), ""), false);
  const { text, all } = shown(done(), { print: "other" });
  assert.equal(text(".rv-stale"), "Outdated");
  assert.match(text(".rv-op-go"), /Ask again/);
  assert.doesNotMatch(all("section").map((each) => each.textContent).join(""), /Two at once/);
});

test("only the points still open and in place wait to be fixed", () => {
  assert.equal(waitingOf(done({ findings: [finding(), finding({ gone: true }), finding({ state: "ignored" })] })).length, 1);
  assert.deepEqual(waitingOf({ state: "running" }), []);
});
