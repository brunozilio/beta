import assert from "node:assert/strict";
import { test } from "node:test";
import { buttonOf, changedRows, commandGroups, editedText, effortGroups, matching, pictured, queueKey, replaced, sendable, titled, tokenAt } from "../page/draft.js";
import { moved } from "../page/menu.js";
import { describedIn, effortLabel, modelRows } from "../page/models.js";
import { MOST, roomFor } from "../page/pictures.js";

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

test("the first line is the task's title and the rest its description", () => {
  assert.deepEqual(titled("Refund flow \nKeep the receipt\n\nand the total"), { title: "Refund flow", description: "Keep the receipt\n\nand the total" });
  assert.deepEqual(titled("Only a title"), { title: "Only a title", description: "" });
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

test("the effort and model lists tick what the task has, and a task with no model of its own ticks the board's", () => {
  assert.deepEqual(effortGroups("xhigh")[0].items.filter((item) => item.on).map((item) => item.value), ["xhigh"]);
  assert.equal(effortLabel("nonsense"), "High");
  const rows = modelRows(["a:claude-opus-5-5"], "a:claude-opus-5-5", "a:claude-sonnet-5");
  assert.deepEqual(rows.map((row) => [row.value, row.on]), [["a:claude-opus-5-5", false], ["a:claude-sonnet-5", true]]);
  assert.deepEqual(modelRows(["a:claude-opus-5-5"], "a:claude-opus-5-5", "").map((row) => [row.value, row.on]), [["a:claude-opus-5-5", true]]);
  assert.deepEqual(modelRows([], "a:claude-opus-5-5", "").map((row) => row.value), ["a:claude-opus-5-5"]);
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

test("a model reads its description under its name when its provider gives one, and the name alone otherwise", () => {
  const described = describedIn({ arguments: { model: [{ name: "a:claude-opus-5-5", description: "Strong all-rounder for everyday changes" }, { name: "a:claude-sonnet-5", description: "" }, { description: "nobody" }] } });
  assert.deepEqual(described, { "a:claude-opus-5-5": "Strong all-rounder for everyday changes" });
  const rows = modelRows(["a:claude-opus-5-5", "a:claude-sonnet-5"], "a:claude-opus-5-5", "", described);
  assert.deepEqual(rows.map((row) => [row.title, row.note]), [["Opus 5.5", "Strong all-rounder for everyday changes"], ["Sonnet 5", ""]]);
  const both = modelRows(["a:claude-opus-5-5", "b:gpt-6"], "", "", described);
  assert.deepEqual(both.map((row) => row.note), ["a · Strong all-rounder for everyday changes", "b"]);
  assert.deepEqual(describedIn(null), {});
});
