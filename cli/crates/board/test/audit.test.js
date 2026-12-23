import assert from "node:assert/strict";
import { test } from "node:test";
import { workedCard } from "../page/auditacts.js";
import { brand } from "../page/brand.js";
import { fakeDom } from "./fakedom.js";
import { barName } from "../page/auditchart.js";
import { blocksOf } from "../page/auditlist.js";
import { countsPath, dateOf, edgesOf, filterQuery, narrowed, pagePath, periodCounts, periodOf, rangeOf, readFilter, sliceOf } from "../page/auditquery.js";
import { actText, dayName, linksOf, summaryOf, titleOf } from "../page/auditview.js";

fakeDom();
const noon = new Date(2026, 11, 21, 12, 30);
const day = (month, date) => new Date(2026, month, date).getTime();
const blank = readFilter("#/settings/activity");

test("the filters live in the address and come back from it, a wrong one left out", () => {
  const filter = readFilter("#/settings/activity?q=sign+in&who=sso%3A1&outcome=refused&when=7&day=2026-12-20");
  assert.deepEqual(filter, { words: "sign in", by: "people", who: "sso:1", did: "", via: "", outcome: "refused", when: "7", day: "2026-12-20" });
  assert.deepEqual(readFilter(`#/settings/activity?${filterQuery(filter)}`), filter);
  assert.equal(filterQuery(blank), "");
  assert.deepEqual(readFilter("#/settings/activity?when=soon&day=x"), blank);
  assert.equal(readFilter("#/x?when=2026-12-01_2026-12-03").when, "2026-12-01_2026-12-03");
  assert.equal(rangeOf("_"), null);
});

test("a page is asked with its words, filters, period and the record before it", () => {
  assert.equal(pagePath({ ...blank, words: " sign in " }, {}, null), "/api/audit?q=sign+in&by=people");
  assert.equal(pagePath({ ...blank, who: "sso:1", did: "task move" }, { since: 5, until: 9 }, 4096), "/api/audit?q=&who=sso%3A1&did=task+move&by=people&since=5&until=9&before=4096");
});

test("the counts are asked with the bars of the chart and the start of each period, the oldest first", () => {
  const query = new URLSearchParams(countsPath(blank, periodOf("today", noon), [1, 2, 3], noon).split("?")[1]);
  assert.equal(query.get("edges"), "1,2,3");
  assert.equal(query.get("since"), String(day(11, 21)));
  assert.deepEqual(query.get("periods").split(",").map(Number), [0, day(10, 22), day(11, 15), day(11, 21)]);
  assert.deepEqual(periodCounts({ periods: [9, 5, 3, 1] }), { all: 9, 30: 5, 7: 3, today: 1 });
  assert.equal(periodCounts(null).all, undefined);
});

test("a period starts at a local midnight and a range ends after its last day", () => {
  assert.deepEqual(periodOf("7", noon), { since: day(11, 15) });
  assert.deepEqual(periodOf("30", noon), { since: day(10, 22) });
  assert.deepEqual(periodOf("2026-12-01_2026-12-03"), { since: day(11, 1), until: day(11, 4) });
  assert.deepEqual(periodOf("_2026-12-03"), { since: undefined, until: day(11, 4) });
  assert.deepEqual(periodOf("all"), {});
});

test("the chart has a bar a day, a week or a month, never more than the server takes", () => {
  assert.equal(edgesOf("30", null, noon).length, 31);
  assert.equal(edgesOf("30", null, noon).at(-1), day(11, 22));
  assert.deepEqual(edgesOf("today", null, noon), []);
  assert.deepEqual(edgesOf("all", day(11, 19) + 500, noon), [day(11, 19), day(11, 20), day(11, 21), day(11, 22)]);
  const year = edgesOf("all", new Date(2025, 11, 1).getTime(), noon);
  assert.equal(year[1], new Date(2025, 11, 8).getTime());
  const decade = edgesOf("all", new Date(2018, 5, 9).getTime(), noon);
  assert.equal(decade[1], new Date(2018, 6, 1).getTime());
  for (const edges of [year, decade]) assert.ok(edges.length <= 121 && edges.every((edge, at) => !at || edge > edges[at - 1]));
  assert.equal(edgesOf("2020-01-01_2026-12-03", day(11, 1) + 9, noon)[0], day(11, 1));
});

test("a chosen bar narrows the list to it, and one the chart no longer has to nothing", () => {
  const edges = edgesOf("7", null, noon);
  assert.deepEqual(sliceOf({ day: "2026-12-20" }, edges), { since: day(11, 20), until: day(11, 21) });
  assert.equal(sliceOf({ day: "2026-01-01" }, edges), null);
  assert.equal(dateOf(day(11, 5)), "2026-12-05");
  assert.equal(narrowed(blank), false);
  assert.equal(narrowed({ ...blank, words: " " }), false);
  assert.equal(narrowed({ ...blank, day: "2026-12-20" }), true);
});

test("a bar says in words its day, how many acts and how many were not done", () => {
  const edges = [day(11, 20), day(11, 21), day(11, 22)];
  const year = new Date().getFullYear() === 2026 ? "Dec 20" : "Dec 20, 2026";
  assert.equal(barName(edges, 0, [1204, 3]), `${year}: 1,204 actions, 3 not done`);
  assert.equal(barName(edges, 0, [1, 0]), `${year}: 1 action`);
});

test("a day is named today, yesterday or by its date", () => {
  assert.equal(dayName(day(11, 21) + 1, noon), "Today");
  assert.equal(dayName(day(11, 20), noon), "Yesterday");
  assert.equal(dayName(day(11, 5), noon), "Saturday, December 5");
});

test("a page of records is drawn in blocks, so what is far from the screen can leave it", () => {
  assert.deepEqual(blocksOf(Array.from({ length: 101 }, (_, at) => at)).map((block) => block.length), [50, 50, 1]);
  assert.deepEqual(blocksOf([]), []);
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
  const known = { manages: () => true, card: (id) => (id === "t1" ? { id } : undefined), squad: (id) => id === "p1" };
  const entry = { links: { task: "t1", project: "p2", person: "ana" } };
  const links = linksOf(entry, known);
  assert.deepEqual(links.map((each) => each.label), ["Open task", "Open person"]);
  assert.deepEqual(links.map((each) => each.view), [{ name: "card", id: "t1" }, { name: "settings", id: "people" }]);
  assert.equal(linksOf({ links: { person: "ana" } }, { ...known, manages: () => false }).length, 0);
  assert.equal(linksOf({ links: { person: "server" } }, known).length, 0);
  assert.equal(linksOf({ links: { project: "p1" } }, known)[0].label, "Open squad");
});

test("the activity opens on what people did, and an agent's tool use is one choice away", () => {
  assert.equal(blank.by, "people");
  assert.equal(readFilter("#/settings/activity?by=robots").by, "people");
  const agents = readFilter("#/settings/activity?by=agents");
  assert.equal(filterQuery(agents), "by=agents");
  assert.equal(narrowed(agents), true);
  assert.equal(pagePath(agents, {}, null), "/api/audit?q=&by=agents");
  assert.equal(pagePath({ ...blank, by: "all" }, {}, null), "/api/audit?q=");
});

test("what an agent did reads as its own, on the task and for the person it worked for", () => {
  const cards = [{ id: "a1b2c3d4-0", session: "s1", title: "Refund flow" }];
  const known = { card: () => undefined, people: () => [{ id: "ana", name: "Ana Souza" }], worked: (session, folder) => workedCard(cards, session, folder) };
  const entry = { agent: true, who: "ana", name: "ana", did: "tool", class: "", record: { did: "tool", tool: "Read" }, links: { session: "s1" } };
  const read = (more = {}) => actText({ ...entry, ...more }, known).flat(3).filter(Boolean).map((each) => each.textContent ?? each).join("");
  assert.equal(read(), `${brand.title} used Read · Refund flow · Task of Ana Souza`);
  assert.equal(read({ links: {}, record: { did: "tool", tool: "Read", workspace: "/home/x/.beta/board/tasks/task-a1b2c3/pay" } }), `${brand.title} used Read · Refund flow · Task of Ana Souza`);
  assert.equal(read({ links: { session: "gone" } }), `${brand.title} used Read · Task of Ana Souza`);
  assert.equal(actText({ who: "ana", name: "Ana", did: "task create", class: "", record: {}, links: {} }, known)[0].textContent, "Ana");
});
