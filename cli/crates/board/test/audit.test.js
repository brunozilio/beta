import assert from "node:assert/strict";
import { test } from "node:test";
import { auditPath, chipValue, linksOf, narrowed, paging, periodOf, summaryOf, titleOf } from "../page/auditview.js";

const noon = new Date(2026, 11, 21, 12, 30);

test("the audit asks for its words, its filters and the page before the last one shown", () => {
  assert.equal(auditPath({ words: "sign in" }, null), "/api/audit?q=sign+in");
  assert.equal(auditPath({ words: "" }, 4096), "/api/audit?q=&before=4096");
  const path = auditPath({ words: "", who: "sso:1", did: "task move", via: "web", outcome: "refused" }, null);
  assert.equal(path, "/api/audit?q=&who=sso%3A1&did=task+move&via=web&outcome=refused");
  const today = auditPath({ period: { id: "today" } }, null, noon);
  assert.equal(today, `/api/audit?q=&since=${new Date(2026, 11, 21).getTime()}`);
});

test("a period starts at a local midnight and a range ends after its last day", () => {
  assert.deepEqual(periodOf({ id: "7" }, noon), { since: new Date(2026, 11, 15).getTime() });
  assert.deepEqual(periodOf({ id: "30" }, noon), { since: new Date(2026, 10, 22).getTime() });
  assert.deepEqual(periodOf({ id: "range", from: "2026-12-01", to: "2026-12-03" }), { since: new Date(2026, 11, 1).getTime(), until: new Date(2026, 11, 4).getTime() });
  assert.deepEqual(periodOf({ id: "range", from: "", to: "2026-12-03" }), { since: undefined, until: new Date(2026, 11, 4).getTime() });
  assert.deepEqual(periodOf(undefined), {});
});

test("the audit offers more while there is a next page and says when nothing matched", () => {
  assert.deepEqual(paging(100, 4096), { more: true, none: false });
  assert.deepEqual(paging(40, null), { more: false, none: false });
  assert.deepEqual(paging(0, null), { more: false, none: true });
  assert.equal(narrowed({ words: " " }), false);
  assert.equal(narrowed({ words: "", outcome: "failed" }), true);
  assert.equal(narrowed({ period: { id: "today" } }), true);
});

test("a chip names what it keeps to", () => {
  const facets = { people: [{ id: "sso:1", name: "Ana" }] };
  assert.equal(chipValue("who", { who: "sso:1" }, facets), "Ana");
  assert.equal(chipValue("who", { who: "gone" }, facets), "gone");
  assert.equal(chipValue("outcome", { outcome: "refused" }, facets), "Refused");
  assert.equal(chipValue("period", { period: { id: "range", from: "2026-12-01", to: "2026-12-03" } }, facets), "2026-12-01 – 2026-12-03");
  assert.equal(chipValue("via", {}, facets), "");
});

test("a record is titled by its class and activity, an earlier line by what was done", () => {
  const modern = { class: "API Activity", activity: "Update", did: "task move", fields: [["unmapped.column", "Done"], ["entity.type", "setting"], ["entity.name", "model"]], links: { task: "t1" } };
  assert.equal(titleOf(modern), "API Activity · Update");
  assert.deepEqual(summaryOf(modern), { column: "Done", setting: "model", task: "t1" });
  const failed = { class: "Entity Management", activity: "Create", did: "project create", fields: [["entity.type", "project"], ["entity.name", "project create"]], links: {} };
  assert.deepEqual(summaryOf(failed), {});
  const earlier = { class: "", did: "run", record: { did: "run", command: "access" } };
  assert.equal(titleOf(earlier), "run");
  assert.deepEqual(summaryOf(earlier), { did: "run", command: "access" });
});

test("a record links only to the screens the page has for what it names", () => {
  const opened = [];
  const known = { open: (view) => opened.push(view), manages: true, task: (id) => id === "t1", squad: (id) => id === "p1" };
  const entry = { links: { task: "t1", project: "p2", person: "ana" } };
  const links = linksOf(entry, known);
  assert.deepEqual(links.map((each) => each.label), ["Open task", "Open person"]);
  links[0].run();
  assert.deepEqual(opened, [{ name: "card", id: "t1" }]);
  assert.equal(linksOf({ links: { person: "ana" } }, { ...known, manages: false }).length, 0);
  assert.equal(linksOf({ links: { project: "p1" } }, known)[0].label, "Open squad");
});
