import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
globalThis.localStorage = { getItem: () => null };
const app = `data:text/javascript,${encodeURIComponent("export const asked = []; export const answers = []; export const state = { may: { drive: true }, projects: [] }; export const api = async (method, path) => { asked.push(path); return answers.shift(); };")}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name, context)) });
const { answers, asked, state } = await import(app);
const { amountSaid, createLimitNotice, shareUsed, spentPath, usedView, warned } = await import("../page/limits.js");
const settled = () => new Promise((done) => setImmediate(done));

test("the month begins on its first day where the person is", () => {
  assert.equal(spentPath("s", new Date(2026, 11, 23, 15)), `/api/projects/s/spent?since=${new Date(2026, 11, 1).getTime()}`);
});

test("a squad is warned from 80% of its limit on, and never with no limit", () => {
  assert.equal(warned({ limit: 500, spent: 399.9 }, "Shop"), "");
  assert.equal(warned({ limit: 500, spent: 400 }, "Shop"), "Shop used 80% of the month's limit");
  assert.equal(warned({ limit: 500, spent: 499.99 }, "Shop"), "Shop used 99% of the month's limit");
  assert.equal(warned({ limit: 500, spent: 620 }, "Shop"), "Shop reached the month's limit");
  assert.equal(warned({ limit: null, spent: 9000 }, "Shop"), "");
  assert.equal(shareUsed(undefined), 0);
  assert.equal(amountSaid({ limit: 500, spent: 212 }), "$212.00 of $500.00 this month");
  assert.equal(amountSaid({ limit: null, spent: 0 }), "$0.00 this month");
});

test("the squad's page says who spent, the bar only with a limit", () => {
  const who = [{ id: "ana", spent: 148 }, { id: "bia", spent: 0 }];
  const [bar, , list] = usedView({ limit: 500, spent: 148, who }, (each) => each.id);
  assert.ok(bar);
  assert.deepEqual(list.children.map((each) => each.textContent), ["ana$148.00"]);
  assert.equal(usedView({ limit: 0, spent: 148, who }, (each) => each.id)[0], null);
  assert.equal(usedView(null), null);
});

test("the notice asks at most once a minute, only for a squad with a limit, and leaves with it", async () => {
  let now = 1;
  const notice = createLimitNotice({ clock: () => now });
  state.projects = [{ id: "a", name: "Shop", limit: 500 }, { id: "b", name: "Other", limit: null }];
  answers.push({ limit: 500, spent: 450 }, { limit: 500, spent: 510 });
  notice.show("a");
  notice.show("a");
  await settled();
  assert.equal(asked.length, 1);
  assert.equal(notice.element.hidden, false);
  assert.match(notice.element.textContent, /^Shop used 90%/);
  now += 60_001;
  notice.show("a");
  await settled();
  assert.match(notice.element.textContent, /^Shop reached/);
  notice.show("b");
  await settled();
  assert.equal(notice.element.hidden, true);
  assert.equal(asked.length, 2);
  state.may = { drive: false };
  notice.show("a");
  assert.equal(asked.length, 2);
});
