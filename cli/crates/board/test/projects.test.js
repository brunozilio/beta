import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { autonomyField } from "../page/autonomy.js";
import { toggleMenu } from "../page/menu.js";
import { squadBadge } from "../page/avatar.js";
import { KEPT, cloneOf, editsOf, initialOf, moved, optionsOf, valueOf } from "../page/squads.js";
import { element, fakeDom, press } from "./fakedom.js";

const fields = [...KEPT, "issues"];

test("a repository cloned from the code host is named by its owner and name", () => {
  assert.equal(cloneOf("/home/srv/.beta/repos/server/acme/shop"), "acme/shop");
  assert.equal(cloneOf("/home/srv/.beta/repos/ana/acme/shop"), "acme/shop");
  assert.equal(cloneOf("/home/srv/code/shop"), "");
  assert.equal(cloneOf(""), "");
});

test("a squad saved before members existed reads as having none", () => {
  assert.deepEqual(valueOf({ name: "Shop" }, "members"), []);
  assert.equal(valueOf({ name: "Shop" }, "issues"), "");
  assert.equal(valueOf(null, "name"), "");
  assert.equal(valueOf({ limit: 500 }, "limit"), "500");
  assert.equal(valueOf({ limit: null }, "limit"), "");
});

test("a squad that never chose fixes and merges by itself, and picking another level is kept", () => {
  assert.equal(valueOf(null, "autonomy"), "merge");
  assert.equal(valueOf({ name: "Shop" }, "autonomy"), "merge");
  assert.equal(valueOf({ autonomy: "off" }, "autonomy"), "off");
  fakeDom();
  let level = "merge";
  const field = autonomyField({ now: () => level, change: (next) => (level = next) });
  const on = () => field.querySelectorAll("[aria-checked]").filter((each) => each.getAttribute("aria-checked") === "true").map((each) => each.textContent);
  assert.deepEqual(field.querySelectorAll("[aria-checked]").map((each) => each.textContent), ["Fix and merge", "Only fix", "Off"]);
  assert.deepEqual(on(), ["Fix and merge"]);
  field.querySelectorAll("[aria-checked]")[2].click();
  assert.equal(level, "off");
  assert.deepEqual(on(), ["Off"]);
  assert.ok(field.textContent.includes("Findings, conflicts, checks and merges wait for you"));
});

test("a squad saves only the fields that differ from what was sent before", () => {
  const saved = { name: "Cart", folders: ["/a"], members: ["ana"], context: "Rust", limit: 50, issues: "SHOP" };
  const fields = [...KEPT, "issues"];
  const base = Object.fromEntries(fields.map((field) => [field, valueOf(saved, field)]));
  assert.deepEqual(editsOf({ ...base }, base, fields), {});
  assert.deepEqual(editsOf({ ...base, members: ["ana", "bia"], issues: "" }, base, fields), { members: ["ana", "bia"], issues: "" });
  assert.deepEqual(editsOf({ ...base, folders: [] }, base, fields), { folders: [] });
});

test("a space kept on a squad but no longer listed is still offered by its key", () => {
  const source = { field: "issues", spaces: [{ key: "SHOP", name: "Shop" }] };
  assert.deepEqual(optionsOf(source, "SHOP"), [{ key: "SHOP", name: "Shop" }]);
  assert.deepEqual(optionsOf(source, "OLD").map((each) => each.key), ["OLD", "SHOP"]);
  assert.deepEqual(optionsOf({ spaces: null }, ""), []);
});

test("j and k move through the squads and stop at the new squad row and at the first", () => {
  const ids = ["a", "b", ""];
  assert.equal(moved(ids, "a", 1), "b");
  assert.equal(moved(ids, "b", 1), "");
  assert.equal(moved(ids, "", 1), "");
  assert.equal(moved(ids, "a", -1), "a");
  assert.equal(moved(ids, "", -1), "b");
});

test("a menu that keeps stays open while picking, keeps what was typed and ticks what was picked", () => {
  const body = fakeDom();
  const anchor = element();
  body.append(anchor);
  let held = [];
  const left = [];
  const groups = () => [
    { items: ["ana", "bia"].map((name) => ({ label: name, on: held.includes(name), run: () => (held = held.includes(name) ? held.filter((one) => one !== name) : [...held, name]) })) },
    { items: [{ label: "elsewhere", leaves: true, run: () => left.push("elsewhere") }] },
  ];
  toggleMenu({ anchor, label: "People", search: true, keep: true, groups });
  const input = () => body.querySelector(".sel-input");
  input().value = "bi";
  input().dispatchEvent(new Event("input"));
  press(body.querySelector(".sel"), "Enter");
  assert.deepEqual(held, ["bia"]);
  assert.equal(body.querySelectorAll(".sel").length, 1);
  assert.equal(input().value, "bi");
  assert.equal(body.querySelectorAll(".sel-tick").length, 1);
  press(body.querySelector(".sel"), "Enter");
  assert.deepEqual(held, []);
  assert.equal(body.querySelectorAll(".sel-tick").length, 0);
  input().value = "else";
  input().dispatchEvent(new Event("input"));
  press(body.querySelector(".sel"), "Enter");
  assert.deepEqual(left, ["elsewhere"]);
  assert.equal(body.querySelectorAll(".sel").length, 0);
});

test("the context of a squad is plain text, saved as typed", () => {
  const page = readFileSync(new URL("../page/projects.js", import.meta.url), "utf8");
  assert.match(page, /textarea\.input\.sq-area/);
  assert.doesNotMatch(page, /contenteditable|createEditor/);
});

test("the squads screen renders the tracker fields the server lists and names none itself", () => {
  const page = readFileSync(new URL("../page/projects.js", import.meta.url), "utf8");
  assert.doesNotMatch(page, /jira|confluence|zephyr/i);
  assert.match(page, /source\.field/);
});

test("a squad's square shows the first letter of its name, whatever the script, or a whole emoji", () => {
  assert.equal(initialOf("payments"), "P");
  assert.equal(initialOf("  érica"), "É");
  assert.equal(initialOf("支付"), "支");
  assert.equal(initialOf("платежи"), "П");
  assert.equal(initialOf("👩‍💻 Platform"), "👩‍💻");
  assert.equal(initialOf("🇧🇷 Brasil"), "🇧🇷");
  assert.equal(initialOf(""), "");
});

test("a squad keeps its colour when it is renamed, and the row of a new one has a plus and no colour", () => {
  fakeDom();
  const hue = (made) => made.style.getPropertyValue?.("--hue") ?? made.style["--hue"];
  const [before, after] = [squadBadge("pay", "Payments"), squadBadge("pay", "Billing")];
  assert.equal(before.textContent, "P");
  assert.equal(after.textContent, "B");
  assert.ok(hue(before));
  assert.equal(hue(before), hue(after));
  assert.equal(squadBadge("", "New squad").textContent, "");
});

test("New squad is a row like the others, with no box of its own", () => {
  const style = readFileSync(new URL("../page/projects.css", import.meta.url), "utf8");
  for (const rule of style.match(/^.*\.sq-new.*$/gm)) assert.doesNotMatch(rule, /border|margin|height/);
});

test("on a phone New squad stays in sight at the end of a list that scrolls sideways", () => {
  const phone = readFileSync(new URL("../page/phone.css", import.meta.url), "utf8");
  assert.match(phone, /\.sq-list li:has\(\.sq-new\) \{[^}]*position: sticky; right: -16px;[^}]*background: var\(--bg-panel\)/);
});

test("the squad switcher shows the square of the list", () => {
  const side = readFileSync(new URL("../page/side.js", import.meta.url), "utf8");
  assert.match(side, /icon: squadBadge\(each\.id, each\.name\)/);
});

test("an item that asks to be sure changes its text on the first pick and runs on the second", (context) => {
  let now = 1000;
  context.mock.method(performance, "now", () => now);
  const body = fakeDom();
  const anchor = element();
  body.append(anchor);
  let gone = 0;
  toggleMenu({ anchor, label: "Task", groups: [{ items: [{ label: "Delete", sure: "Click again to delete", run: () => gone++ }] }] });
  const row = () => body.querySelector(".sel-row");
  row().click();
  assert.deepEqual([gone, row().querySelector(".sel-label").textContent], [0, "Click again to delete"]);
  row().click();
  assert.equal(gone, 0);
  now += 1000;
  row().click();
  assert.equal(gone, 1);
});
