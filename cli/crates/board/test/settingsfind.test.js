import assert from "node:assert/strict";
import { test } from "node:test";
import { joined } from "../page/accountview.js";
import { foundIn } from "../page/settingsfind.js";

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
