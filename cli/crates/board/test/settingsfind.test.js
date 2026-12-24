import assert from "node:assert/strict";
import { test } from "node:test";
import { joined } from "../page/accountview.js";
import { inOf } from "../page/figures.js";
import { foundIn } from "../page/settingsfind.js";
import { noteOf } from "../page/users.js";

const ALL = { drive: true, manage: true };
const seen = (may, words) => foundIn(may, words).map((each) => [each.id, each.options]);

test("the settings are found by a page's name, by its address and by an option inside it, only among the person's own", () => {
  assert.deepEqual(seen(ALL, "server").map(([id]) => id).includes("server"), true);
  assert.deepEqual(seen(ALL, "theme"), [["profile", ["Theme"]]]);
  assert.deepEqual(seen(ALL, "PAUSE"), [["queue", ["Pause the queue"]]]);
  assert.deepEqual(seen({ drive: true }, "pause"), []);
  assert.deepEqual(seen(ALL, "nowhere"), []);
  assert.ok(seen(ALL, "").every(([, options]) => !options.length));
});

test("an account the person and everyone have is one row with both origins", () => {
  const row = (who, id) => ({ kind: "tool", who, id });
  assert.deepEqual(joined([row("own", "a"), row("own", "b"), row("server", "a")]).map((group) => group.map((each) => each.who + each.id)), [["owna", "servera"], ["ownb"]]);
});

test("what renews says in how long, never less than a minute", () => {
  const now = 1_800_000_000_000;
  assert.deepEqual([inOf(now + 2 * 86_400_000, now), inOf(now + 5 * 3_600_000, now), inOf(now + 1000, now), inOf("soon", now)], ["in 2 days", "in 5 hours", "in 1 minute", "soon"]);
});

test("a person's row says when they were last here and their squads, in place of how they sign in", () => {
  const squads = [{ name: "Payments", members: ["ana"] }, { name: "Growth", members: ["bia"] }];
  assert.equal(noteOf({ id: "ana", from: "people", active: true, seen: Date.now() - 2 * 3_600_000 }, squads), "Last access 2 hours ago · Payments");
  assert.equal(noteOf({ id: "eva", from: "sso", active: null, seen: 0 }, squads), "Company account · No recent access");
  assert.equal(noteOf({ id: "ana", from: "people", active: false }, squads), "No access");
});
