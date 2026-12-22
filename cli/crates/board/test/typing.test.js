import assert from "node:assert/strict";
import { test } from "node:test";
import { endedNote, forgetTyped, keepTyped, typedBy } from "../../web/page/kept.js";
import { fakeDom } from "./fakedom.js";

fakeDom();
const { briefOf } = await import("../page/brief.js");
const { createDrafts } = await import("../page/draft.js");
const { gathered, handedBack } = await import("../page/typing.js");

const WORDS = { ended: "ended", endedtyped: "typed" };

function shelf(most = Infinity) {
  const kept = new Map();
  return {
    size: () => kept.size,
    getItem: (key) => kept.get(key) ?? null,
    removeItem: (key) => kept.delete(key),
    setItem: (key, text) => {
      if (text.length > most) throw new Error("full");
      kept.set(key, text);
    },
  };
}

test("what was typed comes back once, to the person who typed it", () => {
  const store = shelf();
  keepTyped("ana", { dock: 1 }, store);
  assert.equal(endedNote(WORDS, store), "typed");
  assert.deepEqual(typedBy("ana", store), { dock: 1 });
  assert.equal(store.size(), 0);
  assert.equal(typedBy("ana", store), null);
});

test("another person who signs in there gets nothing and leaves nothing kept", () => {
  const store = shelf();
  keepTyped("ana", { dock: 1 }, store);
  assert.equal(typedBy("bia", store), null);
  assert.equal(store.size(), 0);
  assert.equal(typedBy("ana", store), null);
});

test("the sign-in says why it is asked again only after an entry ended", () => {
  const store = shelf();
  assert.equal(endedNote(WORDS, store), "");
  keepTyped("ana", null, store);
  assert.equal(endedNote(WORDS, store), "ended");
  forgetTyped(store);
  assert.equal(endedNote(WORDS, store), "");
  const small = shelf(60);
  keepTyped("ana", "x".repeat(100), small);
  assert.equal(endedNote(WORDS, small), "ended");
  store.setItem("typing", "{broken");
  assert.equal(typedBy("ana", store), null);
});

test("each task's message goes back to its own field, before what was typed since", () => {
  const drafts = createDrafts();
  drafts.turn("one", { text: "for the board", images: [] });
  const kept = JSON.parse(JSON.stringify(drafts.texts({ text: "for one", images: ["data:"] })));
  assert.deepEqual(kept, [["", "for the board"], ["one", "for one"]]);
  const after = createDrafts();
  assert.equal(after.fill(kept, { text: "", images: [] }).text, "for the board");
  assert.equal(after.turn("one", { text: "for the board", images: [] }).text, "for one");
  assert.equal(after.fill([["one", "older"]], { text: "newer", images: [] }).text, "older\nnewer");
});

test("a comment, an edited plan, a review note and a brief are kept, and what nobody touched is not", () => {
  const step = (text) => ({ from: 0, text, on: true });
  const review = { composing: { path: "a.rs", side: "new", line: 3, text: "why" }, editing: null, replies: [["t1", "yes"]] };
  const docs = {
    quiet: { comments: [], commenting: null, planning: { item: "p", before: [step("a")], rows: [step("a")] }, talking: () => null },
    plan: { comments: [{ quote: "q", text: "c" }], commenting: { quote: "w", text: "half", at: {} }, planning: { item: "p", before: [step("a")], rows: [step("b")] } },
    review: { talking: () => review },
  };
  const brief = { problem: "half a problem", criteria: [] };
  handedBack({ briefs: [["draft", brief]] }, {});
  const kept = JSON.parse(JSON.stringify(gathered({ docs, dock: null })));
  assert.deepEqual(Object.keys(kept.docs), ["plan", "review"]);
  const now = {};
  let dock = null;
  handedBack({ ...kept, dock: "text" }, { docOf: (id) => (now[id] ||= { expanded: 1 }), dock: (text) => (dock = text) });
  assert.equal(dock, "text");
  assert.deepEqual(now.review, { expanded: 1, talk: review });
  assert.equal(now.plan.planning.rows[0].text, "b");
  assert.equal(now.plan.commenting.text, "half");
  assert.deepEqual(briefOf({ id: "draft" }), brief);
  assert.deepEqual(gathered({ docs: now, dock: null }).docs.review.talk, review);
});
