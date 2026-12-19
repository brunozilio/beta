import { el, prose } from "./dom.js";

const SUBJECTS = ["command", "file_path", "path", "pattern", "url", "query", "description", "prompt"];
const LONGEST = 20000;

function subject(args) {
  const name = SUBJECTS.find((each) => typeof args?.[each] === "string");
  return name ? args[name].split("\n")[0] : "";
}

function cut(text) {
  return text.length > LONGEST ? `${text.slice(0, LONGEST)}\n…` : text;
}

function diff(text) {
  const lines = cut(text).split("\n").map((line) => {
    const kind = line.startsWith("+") ? "added" : line.startsWith("-") ? "removed" : "same";
    return el("span", { class: kind }, `${line}\n`);
  });
  return el("pre", { class: "diff", tabindex: "0" }, lines);
}

function tool(item) {
  const state = item.ok === undefined ? "running" : item.ok ? "ok" : "failed";
  const mark = { running: "…", ok: "✓", failed: "✕" }[state];
  return el(
    "details",
    { class: `tool ${state}`, open: state === "failed" },
    el("summary", {}, el("span", { class: "mark" }, mark), el("strong", {}, item.name), el("span", { class: "subject" }, subject(item.args))),
    item.diff ? diff(item.diff) : el("pre", { tabindex: "0" }, cut(JSON.stringify(item.args, null, 2))),
    item.result ? el("pre", { tabindex: "0" }, cut(item.result)) : null,
  );
}

function agent(item) {
  return el(
    "details",
    { class: `tool ${item.ended || "running"}` },
    el("summary", {}, el("span", { class: "mark" }, item.ended ? (item.ended === "done" ? "✓" : "✕") : "…"), el("strong", {}, item.agent), el("span", { class: "subject" }, item.step && !item.ended ? item.step : item.label)),
    prose(item.text || item.label),
  );
}

export function drawn(item, words) {
  switch (item.kind) {
    case "prompt":
      return el("div", { class: "prompt" }, item.text);
    case "text":
      return el("div", { class: "answer" }, prose(item.text));
    case "thinking":
      return el("details", { class: "thinking" }, el("summary", {}, words.thinking), prose(item.text));
    case "tool":
      return tool(item);
    case "agent":
      return agent(item);
    default:
      return el("p", { class: "note" }, item.text);
  }
}

export class Timeline {
  constructor(words) {
    this.words = words;
    this.node = el("div", { class: "timeline", role: "log", "aria-live": "polite" });
    this.kept = [];
  }

  draw(items) {
    const near = this.node.scrollHeight - this.node.scrollTop - this.node.clientHeight < 80;
    items.forEach((item, at) => {
      const line = JSON.stringify(item);
      const before = this.kept[at];
      if (before?.line === line) return;
      const node = drawn(item, this.words);
      if (before) {
        if (before.node.open !== undefined && node.open !== undefined) node.open = before.node.open || node.open;
        before.node.replaceWith(node);
      } else this.node.append(node);
      this.kept[at] = { line, node };
    });
    for (const gone of this.kept.splice(items.length)) gone.node.remove();
    if (near) this.node.scrollTop = this.node.scrollHeight;
  }
}
