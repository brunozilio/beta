import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";
import { createStageModels, roleOf } from "../page/stagemodels.js";

const OPUS = "claude:claude-opus-5-6";
const now = (more = {}) => ({ models: [], model: OPUS, effort: "high", tiers: {}, smalls: { claude: "claude:claude-haiku-5-5" }, ...more });

test("each stage names the model that leads it, its small one told beside it", () => {
  const chosen = now({ model: "claude:claude-sonnet-5-6", tiers: { execute: { model: OPUS }, build_small: { model: "openai:gpt-6.3" } } });
  assert.deepEqual(roleOf("plan", chosen), { model: "claude:claude-sonnet-5-6", tip: "Main: Sonnet 5.6 High · Small: Haiku 5.5 Low" });
  assert.deepEqual(roleOf("build", chosen), { model: OPUS, tip: "Main: Opus 5.6 High · Small: gpt-6.3 Low" });
  assert.deepEqual(roleOf("build", now({ tiers: { execute: { model: "openai:gpt-6.3", effort: "low" } } })), { model: "openai:gpt-6.3", tip: "Main: gpt-6.3 Low · Small: gpt-6.3 Low" });
});

test("a build with no choice of its own names the model and effort that planned", () => {
  assert.deepEqual(roleOf("build", now({ effort: "medium" })), { model: OPUS, tip: "Main: Opus 5.6 Medium · Small: Haiku 5.5 Low" });
});

test("a small model the accounts do not offer gives way to the main one, and a task with no model asks for one", () => {
  assert.equal(roleOf("plan", now({ models: [OPUS] })).tip, "Main: Opus 5.6 High · Small: Opus 5.6 Low");
  assert.match(roleOf("plan", now({ model: "" })).tip, /^Main: Choose a model/);
  fakeDom();
  const models = createStageModels({ now: () => now({ model: "" }), may: () => true, choose: () => {} });
  assert.equal(models.of("plan").textContent, "Choose a model");
});

test("the review is read by its own model, and by nobody while none was chosen", () => {
  assert.deepEqual(roleOf("review", now()), { model: "", none: true, tip: "Review: No model" });
  assert.deepEqual(roleOf("review", now({ tiers: { review: { model: "openai:gpt-6.3" } } })), { model: "openai:gpt-6.3", tip: "Review: gpt-6.3 High" });
  assert.deepEqual(roleOf("review", now({ tiers: { review: { model: "off" } } })), { model: "", none: true, tip: "Review: No model" });
});

function opened(stage, held) {
  const body = fakeDom();
  const models = createStageModels({ now: () => held, may: () => true, choose: (fields) => Object.assign(held, fields) });
  const button = models.of(stage);
  body.append(button);
  button.click();
  const names = () => body.querySelectorAll(".grid-name").map((each) => each.textContent);
  const listed = () => body.querySelectorAll(".sel-row").map((each) => each.querySelector(".sel-label").textContent);
  return { body, button, models, names, listed };
}

test("the button beside a stage opens that stage's rows and no other", () => {
  assert.deepEqual(opened("plan", now()).names(), ["Main", "Small"]);
  assert.deepEqual(opened("build", now()).names(), ["Main", "Small"]);
  assert.deepEqual(opened("review", now()).names(), ["Review"]);
});

test("a choice for the plan is the build's too until the build has its own", () => {
  const held = now({ models: [OPUS, "openai:gpt-6.3"] });
  const plan = opened("plan", held);
  plan.body.querySelectorAll(".grid-model")[0].click();
  plan.body.querySelectorAll(".sel-row").at(-1).click();
  assert.deepEqual([held.model, held.tiers], ["openai:gpt-6.3", {}]);
  assert.equal(roleOf("build", held).model, "openai:gpt-6.3");
  const build = opened("build", held);
  build.body.querySelectorAll(".grid-model")[1].click();
  build.body.querySelectorAll(".sel-row")[0].click();
  assert.deepEqual(held.tiers, { build_small: { model: OPUS } });
  assert.equal(roleOf("plan", held).tip, "Main: gpt-6.3 High · Small: gpt-6.3 Low");
});

test("a review left to a person keeps a mark that opens the same menu", () => {
  const held = now({ models: [OPUS] });
  const { body, button, models, listed } = opened("review", held);
  body.querySelectorAll(".grid-model")[0].click();
  assert.deepEqual(listed(), ["No model", "Opus 5.6"]);
  body.querySelectorAll(".sel-row")[0].click();
  assert.deepEqual(held.tiers, { review: { model: "off" } });
  assert.equal(models.of("review"), button);
  assert.deepEqual([button.tagName, button.textContent, button.getAttribute("aria-label")], ["BUTTON", "", "Review: No model"]);
  assert.equal(button.children.length, 1);
  body.querySelectorAll(".grid-model")[0].click();
  body.querySelectorAll(".sel-row")[1].click();
  assert.deepEqual(held.tiers, { review: { model: OPUS } });
});

test("whoever drives gets a button, anyone else plain words, and only the three stages that use a model have one", () => {
  fakeDom();
  let drives = true;
  let held = now();
  const models = createStageModels({ now: () => held, may: () => drives, choose: () => {} });
  assert.deepEqual(["brief", "shipped"].map(models.of), [null, null]);
  const plan = models.of("plan");
  assert.deepEqual([plan.tagName, plan.textContent, plan.getAttribute("aria-label")], ["BUTTON", "Opus 5.6", "Main: Opus 5.6 High · Small: Haiku 5.5 Low"]);
  held = now({ model: "claude:claude-sonnet-5-6" });
  assert.equal(models.of("plan"), plan);
  assert.equal(plan.textContent, "Sonnet 5.6");
  const key = models.key();
  drives = false;
  assert.notEqual(models.key(), key);
  assert.deepEqual([models.of("plan").tagName, models.of("plan").textContent], ["SPAN", "Sonnet 5.6"]);
});
