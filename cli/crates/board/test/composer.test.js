import assert from "node:assert/strict";
import { test } from "node:test";
import { buttonOf, changedRows, commandGroups, createDrafts, editedText, matching, pictured, queueKey, replaced, sendable, tokenAt } from "../page/draft.js";
import { moved } from "../page/menu.js";
import { EFFORTS, effortAt, effortLabel, modelRows, nearest, stepped } from "../page/models.js";
import { createPicker } from "../page/picker.js";
import { MOST, roomFor } from "../page/pictures.js";
import { fakeDom, press } from "./fakedom.js";

test("an empty field stops the running agent, and text or an image sends instead", () => {
  assert.equal(buttonOf({ text: "  ", images: 0, titled: false, running: true }), "stop");
  assert.equal(buttonOf({ text: "go on", images: 0, titled: false, running: true }), "send");
  assert.equal(buttonOf({ text: "", images: 1, titled: false, running: true }), "send");
  assert.equal(buttonOf({ text: "", images: 0, titled: false, running: false }), "off");
});

test("a new task needs words for its title, an image alone is not enough", () => {
  assert.ok(!sendable({ text: "", images: 2, titled: true }));
  assert.ok(sendable({ text: "Fix it", images: 0, titled: true }));
  assert.ok(sendable({ text: "", images: 1, titled: false }));
});

test("a sign opens its list only at the start of a word, and the words after it filter", () => {
  assert.deepEqual(tokenAt("see #src/ma", 11, ["#", "@", "/"]), { sign: "#", start: 4, query: "src/ma" });
  assert.deepEqual(tokenAt("/comp", 5, ["@", "/"]), { sign: "/", start: 0, query: "comp" });
  assert.deepEqual(tokenAt("ask @rev", 8, ["@", "/"]), { sign: "@", start: 4, query: "rev" });
  assert.equal(tokenAt("a/b", 3, ["@", "/"]), null);
  assert.equal(tokenAt("use /tmp/x", 10, ["@", "/"]), null);
  assert.equal(tokenAt("see #src", 8, ["@", "/"]), null);
  assert.equal(tokenAt("done ", 5, ["#", "@", "/"]), null);
});

test("a chosen row takes the place of what was typed after its sign", () => {
  const token = tokenAt("look at #ma and more", 11, ["#"]);
  assert.deepEqual(replaced("look at #ma and more", token, 11, "#src/main.rs "), { text: "look at #src/main.rs  and more", caret: 21 });
});

test("the command list offers the task's actions, then model and effort, the skills and the commands, and typing filters them", () => {
  const groups = commandGroups({
    actions: [{ id: "plan", label: "Start planning", word: "/plan", run: () => {} }],
    entries: [{ name: "compact", description: "Summarize the conversation" }],
    skills: [["review", "Review a change"]],
    model: "claude:claude-opus-5-5",
    effort: "max",
  });
  assert.deepEqual(groups.map((group) => group.label), ["Actions", "Model", "Skills", "Commands"]);
  assert.deepEqual(groups[0].items.map((item) => [item.label, item.side]), [["Start planning", "/plan"]]);
  assert.deepEqual(groups[1].items.map((item) => [item.label, item.side]), [["Switch model", "Opus 5.5"], ["Effort", "Max"]]);
  assert.deepEqual(matching(groups, "comp").flatMap((group) => group.items.map((item) => item.label)), ["/compact"]);
  assert.deepEqual(matching(groups, "review").flatMap((group) => group.items.map((item) => item.kind)), ["skill"]);
  assert.deepEqual(matching(groups, "pla").flatMap((group) => group.items.map((item) => item.kind)), ["action"]);
  assert.deepEqual(matching(groups, "effort").flatMap((group) => group.items.map((item) => item.kind)), ["effort"]);
  assert.deepEqual(commandGroups({ actions: [], entries: [], skills: [], model: "", effort: "high" }).map((group) => group.label), ["Model"]);
});

test("the arrows walk the list and wrap at both ends", () => {
  assert.equal(moved(0, "ArrowDown", 3), 1);
  assert.equal(moved(2, "ArrowDown", 3), 0);
  assert.equal(moved(0, "ArrowUp", 3), 2);
});

test("the model list ticks what the task has, and a task with no model of its own ticks the board's", () => {
  assert.equal(effortLabel("nonsense"), "High");
  const rows = modelRows(["a:claude-opus-5-5"], "a:claude-opus-5-5", "a:claude-sonnet-5");
  assert.deepEqual(rows.map((row) => [row.value, row.on]), [["a:claude-opus-5-5", false], ["a:claude-sonnet-5", true]]);
  assert.deepEqual(modelRows(["a:claude-opus-5-5"], "a:claude-opus-5-5", "").map((row) => [row.value, row.on]), [["a:claude-opus-5-5", true]]);
  assert.deepEqual(modelRows([], "a:claude-opus-5-5", "").map((row) => row.value), ["a:claude-opus-5-5"]);
  assert.deepEqual(modelRows(["a:claude-opus-5-5"], "a:claude-opus-5-5", "local:gemma-4").map((row) => [row.value, row.on]), [["a:claude-opus-5-5", false]]);
});

test("no more images are taken than the five a message holds", () => {
  assert.equal(MOST, 5);
  assert.equal(roomFor(0, 3), 3);
  assert.equal(roomFor(3, 4), 2);
  assert.equal(roomFor(5, 1), 0);
});

test("with messages queued, command enter in an empty field sends the first now and arrow up edits the last", () => {
  const key = (key, more = {}) => queueKey({ key, shift: false, command: false, empty: true, queued: 2, ...more });
  assert.equal(key("Enter", { command: true }), "now");
  assert.equal(key("ArrowUp"), "edit");
  assert.equal(key("Enter"), null);
  assert.equal(key("ArrowUp", { empty: false }), null);
  assert.equal(key("Enter", { command: true, empty: false }), null);
  assert.equal(key("ArrowUp", { queued: 0 }), null);
  assert.equal(key("ArrowUp", { shift: true }), null);
});

test("a queued message taken back to edit goes before what is already typed, with its pictures", () => {
  assert.equal(editedText("check the retry", ""), "check the retry");
  assert.equal(editedText("check the retry", "and the log"), "check the retry\nand the log");
  assert.deepEqual(pictured([{ type: "image/png", data: "AAA" }]), ["data:image/png;base64,AAA"]);
  assert.deepEqual(pictured(undefined), []);
});

test("only the queued rows that changed enter or leave, so the rest stay still", () => {
  assert.deepEqual(changedRows(["a", "b"], [{ id: "b" }, { id: "c" }]), { leaving: ["a"], entering: ["c"] });
  assert.deepEqual(changedRows([], []), { leaving: [], entering: [] });
});

test("the effort slider holds every effort up to max, and one it does not know stands at high", () => {
  assert.deepEqual(EFFORTS.map((each) => effortAt(each.value)), [0, 1, 2, 3, 4]);
  assert.equal(EFFORTS.at(-1).value, "max");
  assert.equal(EFFORTS[effortAt("nonsense")].value, "high");
});

const MODELS = ["claude:claude-opus-5-5", "claude:claude-sonnet-5", "openai:gpt-5"];

function opened(more = {}) {
  const body = fakeDom();
  const local = { models: MODELS, model: MODELS[0], effort: "high", tiers: {}, smalls: { claude: MODELS[1] }, ...more };
  const picker = createPicker({ now: () => local, choose: (fields) => Object.assign(local, fields) });
  body.append(picker.button);
  const rows = () => body.querySelectorAll(".grid-row").map((each) => [".grid-model", ".grid-level"].map((part) => each.querySelector(part).textContent));
  const listed = () => body.querySelectorAll(".sel-row").map((each) => each.querySelector(".sel-label").textContent);
  const whole = () => {
    picker.open();
    body.querySelectorAll(".sel-row").at(-1).click();
  };
  return { body, local, picker, rows, listed, whole };
}

test("the picker shows every agent's model and effort at once, what follows from the plan told apart from what was chosen", () => {
  const { body, picker, rows, whole } = opened({ tiers: { review: { model: MODELS[2], effort: "max" } } });
  whole();
  assert.deepEqual(rows(), [["Opus 5.5", "High"], ["Sonnet 5", "Low"], ["Opus 5.5", "High"], ["Sonnet 5", "Low"], ["gpt-5", "Max"]]);
  assert.deepEqual(body.querySelectorAll(".grid-row").map((row) => row.classList.contains("shared")), [false, true, true, true, false]);
  assert.deepEqual(body.querySelectorAll(".grid-stage").map((each) => each.textContent), ["Plan", "Build"]);
  picker.paint();
  assert.equal(picker.button.querySelectorAll(".pick-others")[0].children.length, 1);
  assert.equal(picker.button.dataset.tip, "Review: gpt-5 Max");
});

test("a model is chosen in a list over the grid, which stays open, and the model it would have anyway is no choice", () => {
  const { body, local, picker, rows, listed, whole } = opened();
  whole();
  body.querySelectorAll(".grid-model")[4].click();
  assert.deepEqual(listed(), ["No model", "Opus 5.5", "Sonnet 5", "gpt-5"]);
  assert.equal(body.querySelectorAll(".sel").length, 2);
  body.querySelectorAll(".sel-row")[3].click();
  assert.equal(body.querySelectorAll(".sel").length, 1);
  assert.deepEqual(local.tiers, { review: { model: MODELS[2] } });
  assert.equal(rows()[4][0], "gpt-5");
  body.querySelectorAll(".grid-model")[4].click();
  body.querySelectorAll(".sel-row")[0].click();
  assert.deepEqual(local.tiers, { review: { model: "off" } });
  body.querySelectorAll(".grid-model")[2].click();
  body.querySelectorAll(".sel-row")[0].click();
  assert.equal(local.tiers.execute, undefined);
});

test("the picker opens on one list of models with the effort over it, and the rest is under More options", () => {
  const { body, local, picker, listed } = opened();
  picker.open();
  assert.deepEqual(listed(), ["Opus 5.5", "Sonnet 5", "gpt-5", "More options"]);
  assert.equal(body.querySelectorAll(".grid-dots").length, 1);
  press(body.querySelectorAll(".grid-dots")[0], "End");
  assert.equal(local.effort, "max");
  body.querySelectorAll(".sel-row")[2].click();
  assert.equal(local.model, MODELS[2]);
  assert.equal(body.querySelectorAll(".sel").length, 0);
});

test("leaving a list opened over the grid keeps the grid, and closing the grid closes the list over it", () => {
  const { body, picker, whole } = opened();
  whole();
  body.querySelectorAll(".grid-model")[0].click();
  press(body.querySelectorAll(".sel")[1], "Escape");
  assert.equal(body.querySelectorAll(".sel").length, 1);
  body.querySelectorAll(".grid-model")[0].click();
  picker.button.click();
  assert.equal(body.querySelectorAll(".sel").length, 0);
});

test("the dots of an agent move with the arrows, and an effort equal to the usual one is no choice", () => {
  const { body, local, whole } = opened();
  whole();
  const small = body.querySelectorAll(".grid-dots")[1];
  press(small, "ArrowRight");
  assert.deepEqual(local.tiers, { plan_small: { effort: "medium" } });
  press(small, "Home");
  assert.deepEqual(local.tiers, {});
  press(body.querySelectorAll(".grid-dots")[0], "End");
  assert.equal(local.effort, "max");
});

test("the arrows move the power one stop and stop at both ends, and a press lands on the nearest stop", () => {
  assert.equal(stepped(0, "ArrowRight", 4), 1);
  assert.equal(stepped(3, "ArrowRight", 4), 3);
  assert.equal(stepped(0, "ArrowLeft", 4), 0);
  assert.equal(stepped(2, "Home", 4), 0);
  assert.equal(stepped(0, "End", 4), 3);
  assert.equal(stepped(1, "ArrowDown", 4), 1);
  assert.equal(nearest(0.4, 4), 1);
  assert.equal(nearest(0.9, 4), 3);
  assert.equal(nearest(-1, 4), 0);
});

test("each target keeps its own draft, so moving to another and back loses nothing and sends nothing to the wrong task", () => {
  const drafts = createDrafts();
  const typed = (text, images = []) => ({ text, images });
  assert.equal(drafts.turn("", typed("new idea")), null);
  assert.deepEqual(drafts.turn("a", typed("new idea")), typed(""));
  assert.deepEqual(drafts.turn("b", typed("for a", ["shot"])), typed(""));
  assert.deepEqual(drafts.turn("a", typed("for b")), typed("for a", ["shot"]));
  assert.deepEqual(drafts.turn("", typed("")), typed("new idea"));
  assert.deepEqual(drafts.turn("a", typed("")), typed(""));
});

test("choosing another target for what is typed takes the text along, after what already waited there", () => {
  const drafts = createDrafts();
  const typed = (text, images = []) => ({ text, images });
  assert.equal(drafts.carry("a", typed("take this")), null);
  assert.deepEqual(drafts.turn("b", typed("for a")), typed(""));
  assert.deepEqual(drafts.carry("a", typed("and this", ["two"])), typed("for a\nand this", ["two"]));
  assert.deepEqual(drafts.turn("b", typed("")), typed(""));
});

test("what comes back late goes to the draft it left, wherever that draft is now", () => {
  const drafts = createDrafts();
  const typed = (text, images = []) => ({ text, images });
  const add = (now) => ({ ...now, images: [...now.images, "late"] });
  drafts.turn("a", typed(""));
  const from = drafts.held();
  assert.deepEqual(drafts.give(from, typed("here"), add), typed("here", ["late"]));
  drafts.turn("b", typed("for a"));
  assert.equal(drafts.give(from, typed("for b"), add), null);
  assert.deepEqual(drafts.turn("a", typed("for b")), typed("for a", ["late"]));
  assert.equal(drafts.carry("c", typed("moved")), null);
  assert.deepEqual(drafts.give(from, typed("moved"), add), typed("moved", ["late"]));
  assert.deepEqual(drafts.turn("a", typed("")), typed(""));
});
