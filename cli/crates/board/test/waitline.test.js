import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
globalThis.localStorage = { getItem: () => null };
const app = `data:text/javascript,${encodeURIComponent("export const sent = []; export const state = { lanes: { paused: '', planning: { paused: true }, working: { paused: false } } }; export const api = async (...given) => (sent.push(given), { lanes: state.lanes }); export const attempt = (work) => work(); export const toast = () => {};")}`;
registerHooks({ resolve: (name, context, next) => (name === "./app.js" ? { url: app, shortCircuit: true } : next(name, context)) });
const { sent } = await import(app);
const { STAGES } = await import("../page/cardview.js");
const { pauseButton } = await import("../page/waitline.js");
const { readFileSync } = await import("node:fs");

test("each stage's button pauses or resumes its own queue alone", async () => {
  const [plan, build] = ["planning", "working"].map((id) => pauseButton("button", STAGES.find((each) => each.id === id), () => {}));
  assert.deepEqual([plan.textContent, build.textContent], ["Resume", "Pause"]);
  build.dispatchEvent(new Event("click"));
  plan.dispatchEvent(new Event("click"));
  await new Promise((done) => setImmediate(done));
  assert.deepEqual(sent, [
    ["PUT", "/api/server/queue", { lane: "working", paused: true }],
    ["PUT", "/api/server/queue", { lane: "planning", paused: false }],
  ]);
});

test("the board brings the stages its lines name", () => {
  const board = readFileSync(new URL("../page/board.js", import.meta.url), "utf8");
  assert.match(board, /import \{[^}]*\bSTAGES\b[^}]*\} from "\.\/cardview\.js"/);
});
