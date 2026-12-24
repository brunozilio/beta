import assert from "node:assert/strict";
import { test } from "node:test";
import { enterBoard, keepPlace, keptPlace, placeIn } from "../../web/page/place.js";

const TASK = "#/task/00000000-0000-4000-8000-000000000001";

function shelf() {
  const kept = new Map();
  return { getItem: (key) => kept.get(key) ?? null, setItem: (key, text) => kept.set(key, text), removeItem: (key) => kept.delete(key) };
}

function visited(pathname, hash) {
  const went = [];
  return { pathname, hash, went, reload: () => went.push("reload"), replace: (to) => went.push(to) };
}

test("only a place of the board is kept, never an address", () => {
  for (const hash of [TASK, "#/inbox", "#/", "#/settings/account"]) assert.equal(placeIn(hash), hash);
  for (const hash of ["", null, "#code=abc", "https://evil.example/", "//evil.example", "#//evil.example?x", "#/a:b", "#/<b>", `#/${"a".repeat(300)}`]) assert.equal(placeIn(hash), "", hash);
});

test("signing in on a link to a task opens that task", () => {
  const linked = visited("/", TASK);
  enterBoard(linked);
  assert.deepEqual(linked.went, ["reload"]);
  const plain = visited("/", "");
  enterBoard(plain);
  assert.deepEqual(plain.went, ["/"]);
  const odd = visited("/", "#javascript:alert(1)");
  enterBoard(odd);
  assert.deepEqual(odd.went, ["/"]);
  const apart = visited("/own/authorize", TASK);
  enterBoard(apart);
  assert.deepEqual(apart.went, [`/${TASK}`]);
});

test("the company's sign-in comes back to the link once, always on this server", () => {
  const store = shelf();
  keepPlace(store, { hash: TASK });
  assert.equal(keptPlace(store), `/${TASK}`);
  assert.equal(keptPlace(store), "/");
  store.setItem("place", "//evil.example");
  assert.equal(keptPlace(store), "/");
  keepPlace(store, { hash: "#code=secret" });
  assert.equal(keptPlace(store), "/");
});
