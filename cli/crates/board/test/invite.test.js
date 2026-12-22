import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom, press } from "./fakedom.js";
import { inviteLine, namesOf, passwordRow, reasonsOf, unseen } from "../page/invite.js";
import { roleItems } from "../page/people.js";

const settle = () => new Promise((done) => setTimeout(done));

function opened(call) {
  const body = fakeDom();
  const log = { accepted: [], toasts: [], closed: 0 };
  const made = inviteLine({ call, toast: (text) => log.toasts.push(text), accepted: (name, role) => log.accepted.push([name, role]), closed: () => log.closed++ });
  body.append(made.line);
  const field = made.line.querySelector(".us-names");
  const send = (text) => {
    field.value = text;
    made.line.querySelector(".set-line").dispatchEvent(new Event("submit", { cancelable: true }));
  };
  return { ...log, log, body, line: made.line, field, send, problem: () => made.line.querySelector(".set-problem").textContent };
}

const taken = async (_method, _path, { name }) => {
  if (name === "bia") throw new Error("bia already has access");
  if (name.includes(" ")) throw new Error("a name is up to 64 letters");
  return { name, key: `key-${name}` };
};

test("names are cut at commas, trimmed, and empties and repeats left out", () => {
  assert.deepEqual(namesOf(" ana, ,bia@acme.com,ana,, "), ["ana", "bia@acme.com"]);
  assert.deepEqual(namesOf("  "), []);
});

test("each reason is said once, with the names it is about", () => {
  assert.deepEqual(reasonsOf([{ name: "Ana L", why: "too odd" }, { name: "bia", why: "bia already has access" }, { name: "C D", why: "too odd" }]), ["Ana L, C D: too odd", "bia already has access"]);
});

test("the names refused stay in the field with why, and the others still go", async () => {
  const at = opened(taken);
  at.send("cid, bia, Ana Lima, dan");
  await settle();
  assert.deepEqual(at.log.accepted, [["cid", "viewer"], ["dan", "viewer"]]);
  assert.equal(at.field.value, "bia, Ana Lima");
  assert.match(at.problem(), /bia already has access.*Ana Lima: a name is up to/);
  assert.equal(at.field.getAttribute("aria-invalid"), "true");
  assert.deepEqual(unseen().slice(0, 2), ["dan", "cid"]);
});

test("a second Enter while sending never invites twice, and a name typed meanwhile goes too", async () => {
  const asked = [];
  const waits = [];
  const at = opened((_method, _path, { name }) => {
    asked.push(name);
    return new Promise((done) => waits.push(() => done({ name, key: "k" })));
  });
  at.send("eva");
  assert.equal(at.field.value, "");
  at.send("eva");
  at.send("fabio, eva");
  while (waits.length) {
    waits.shift()();
    await settle();
  }
  assert.deepEqual(asked, ["eva", "fabio"]);
  at.send("");
  assert.equal(asked.length, 2);
});

test("a refusal that comes after the line closed is still told", async () => {
  const at = opened(taken);
  at.send("bia");
  at.line.remove();
  await settle();
  assert.deepEqual(at.log.toasts, ["bia already has access"]);
});

test("Escape closes the line, and neither it nor Enter acts while a word is being composed", () => {
  const at = opened(taken);
  const composing = (key) => Object.assign(new Event("keydown", { cancelable: true }), { key, isComposing: true });
  const enter = composing("Enter");
  at.line.dispatchEvent(enter);
  at.line.dispatchEvent(composing("Escape"));
  assert.equal(enter.defaultPrevented, true);
  assert.equal(at.log.closed, 0);
  press(at.line, "Escape");
  assert.equal(at.log.closed, 1);
});

test("a password stays with its person until it is hidden, and is never kept in the browser", async () => {
  const kept = [];
  globalThis.localStorage = { setItem: (...pair) => kept.push(pair) };
  const at = opened(taken);
  at.send("gil");
  await settle();
  at.send("hugo");
  await settle();
  let hidden = 0;
  const row = passwordRow("gil", { toast: () => {}, hidden: () => hidden++ });
  assert.match(row.textContent, /key-gil/);
  row.querySelectorAll(".icon-btn")[1].click();
  assert.equal(hidden, 1);
  assert.equal(passwordRow("gil", {}), null);
  assert.ok(passwordRow("hugo", {}));
  assert.deepEqual(kept, []);
});

test("every role is offered with what it may do, and picking the current one changes nothing", () => {
  const picked = [];
  const items = roleItems("viewer", (role) => picked.push(role));
  assert.ok(items.every((each) => each.note));
  for (const each of items) each.run();
  assert.deepEqual(picked, ["admin", "operator", "approver"]);
});
