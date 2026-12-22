import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { pullRow } from "../page/prrows.js";
import { stagesOf, toneOf } from "../page/stages.js";

fakeDom();

const card = (more = {}) => ({ id: "c", column: "done", state: "idle", items: [], pull: { number: 7, state: "MERGED" }, ...more });
const deployed = (id, environment, url = `https://${environment}.acme.io`) => ({ id, kind: "pull", event: "deployed", environment, url, repo: "shop", at: Date.now() });
const failed = (id, environment) => ({ id, kind: "pull", event: "deployFailed", environment, url: "https://github.com/acme/shop/actions/runs/3", repo: "shop", at: Date.now() });
const watching = (...states) => [{ repo: "acme/shop", seen: states.map((state, index) => ({ environment: `env${index}`, state })) }];
const ship = (more) => stagesOf(card(more))[4];

test("a deployment is a row that links where it went, and a failed one links its log", () => {
  const row = pullRow(deployed("d", "production"));
  assert.match(row.textContent, /Deployed to production/);
  const link = row.querySelector(".pr-place");
  assert.equal(link.getAttribute("href"), "https://production.acme.io");
  assert.equal(link.getAttribute("rel"), "noopener noreferrer");
  assert.ok(row.querySelector(".pr-open"));
  const bad = pullRow(failed("f", "staging"));
  assert.match(bad.textContent, /Deploy failed on staging/);
  assert.ok(bad.querySelector(".pr-bad"));
  assert.equal(bad.querySelector(".pr-place").getAttribute("href"), "https://github.com/acme/shop/actions/runs/3");
});

test("an address that is not a plain web one shows the environment without a link", () => {
  const row = pullRow(deployed("d", "production", "javascript:alert(1)"));
  assert.match(row.textContent, /Deployed to production/);
  assert.equal(row.querySelector(".pr-place"), null);
});

test("the Deploy step follows the deployments: done, failed, still going or as before without any", () => {
  assert.deepEqual(ship({ items: [deployed("d", "production")] }).steps[1], { name: "Deploy", state: "done", item: "d" });
  const both = ship({ items: [deployed("d", "staging"), failed("f", "production")] });
  assert.deepEqual([both.when, both.steps[1].state, both.steps[1].item], ["now", "fail", "f"]);
  assert.equal(toneOf(card({ items: [failed("f", "production")] }), both), "fail");
  const again = ship({ items: [failed("f", "production"), deployed("d", "production")] });
  assert.deepEqual([again.when, again.steps[1].state], ["past", "done"]);
  const going = ship({ items: [deployed("d", "staging")], deploying: watching("deployed", "pending") });
  assert.deepEqual([going.when, going.steps[1].state], ["now", "work"]);
  assert.deepEqual(ship({ deploying: watching() }).steps[1].state, "done");
  assert.deepEqual(ship({}).steps[1], { name: "Deploy", state: "done", item: null });
  assert.equal(ship({ column: "review", pull: { number: 7, state: "OPEN" } }).steps.at(-1).state, "todo");
});
