import { h, icon, split, relative } from "./dom.js";
import { markdown, highlight, languageOf } from "./md.js";
import { toast } from "./app.js";
import { askedLine } from "./asking.js";
import { consoleOutput } from "./dialogs.js";
import { diffBlock } from "./diffblock.js";
import { commentList } from "./comments.js";
import { repeated, tallyOf } from "./folding.js";
import { shownImages } from "./pictures.js";
import { many, money, t } from "./words.js";

const HIDDEN = new Set(["ExitPlanMode", "Agent", "Task", "SendMessage"]);
const VERBS = {
  Read: () => t("Read|tool"),
  Edit: () => t("Edit|tool"),
  Write: () => t("Write|tool"),
  Grep: () => t("Search|tool"),
  Glob: () => t("Find|tool"),
  REPL: () => t("Run|tool"),
  TodoWrite: () => t("Update|tool"),
  Skill: () => t("Skill|tool"),
  WebFetch: () => t("Fetch|tool"),
  WebSearch: () => t("Search|tool"),
  RepoMap: () => t("Map|tool"),
  ServiceMap: () => t("Map|tool"),
  NotebookEdit: () => t("Edit|tool"),
};

function dotFor(status) {
  if (status === "running") return h("span.dot.ring");
  if (status === "failed") return h("span.dot.red");
  return h("span.dot.green");
}

function step(dot, ...body) {
  return h("div.step", {}, h("div.rail", {}, dot), h("div.body", {}, ...body));
}

function fileLine(verb, path, ctx, aside) {
  const shown = relative(path, ctx.root);
  const { base, dir } = split(shown);
  return h(
    "div.step-line",
    {},
    h("span.verb", {}, verb),
    h("span.file", { title: shown, onclick: () => ctx.openFile?.(shown) }, base),
    dir ? h("span.where", {}, dir) : null,
    aside ? h("span.aside", {}, aside) : null,
  );
}

function terminal(item, ctx) {
  const output = String(item.output ?? "").replace(/\n+$/, "");
  const lines = output ? output.split("\n") : [];
  const open = ctx.expanded.has(item.id);
  const head = lines.length > 8 && !open ? lines.slice(0, 2) : lines;
  const tail = lines.length > 8 && !open ? lines.slice(-4) : [];
  const hidden = lines.length - head.length - tail.length;
  const command = item.name === "REPL" ? item.input?.code : item.input?.command;
  return h(
    `div.term${item.status === "failed" ? ".failed" : ""}`,
    {},
    h("div", {}, h("span.prompt", {}, item.name === "REPL" ? "› " : "$ "), String(command ?? "")),
    head.length ? h("div", { style: { marginTop: "6px" } }, head.map((line) => h("div.tline", {}, line || " "))) : null,
    hidden > 0
      ? h(
          "div.fold",
          {},
          h("button", { onclick: () => ctx.toggle(item.id) }, many("{} more line", "{} more lines", hidden), icon("down")),
          h("span.rule"),
          h("button.under", { onclick: () => navigator.clipboard?.writeText(output).then(() => toast(t("Output copied"))) }, t("Copy output")),
        )
      : open && lines.length > 8
        ? h("div.fold", {}, h("button", { onclick: () => ctx.toggle(item.id) }, t("Show less"), icon("up")), h("span.rule"))
        : null,
    tail.length ? h("div", {}, tail.map((line) => h("div.tline", {}, line || " "))) : null,
    item.status === "running" ? h("div", { style: { color: "var(--muted)" } }, t("Running…")) : null,
  );
}

function tool(item, ctx) {
  const input = item.input || {};
  const verb = VERBS[item.name]?.() ?? item.name;
  const dot = dotFor(item.status);
  if (item.status === "running" && ctx.asking === item.name) {
    const target = h("span.dot.target");
    if (input.file_path) return step(target, fileLine(verb, input.file_path, ctx));
    return step(target, h("div.step-line", {}, h("span.verb", {}, verb), h("span.what", {}, input.description || String(input.command ?? "").split("\n")[0].slice(0, 80))));
  }
  switch (item.name) {
    case "Read":
      return step(dot, fileLine(verb, input.file_path, ctx));
    case "Edit":
    case "Write": {
      const language = languageOf(input.file_path);
      const removed = item.name === "Edit" ? String(input.old_string ?? "").split("\n") : [];
      const added = String((item.name === "Edit" ? input.new_string : input.content) ?? "").replace(/\n$/, "").split("\n");
      const plan = String(input.file_path ?? "").includes(".agents/plans/");
      const closed = plan ? !ctx.expanded.has(`${item.id}:show`) : ctx.expanded.has(`${item.id}:hide`);
      const flip = () => ctx.toggle(plan ? `${item.id}:show` : `${item.id}:hide`);
      const aside = h(
        "button.diffstat.bare.flip",
        { onclick: flip, "aria-label": closed ? t("Show the change") : t("Hide the change") },
        h("span.plus", {}, `+${added.length}`),
        removed.length ? h("span.minus", {}, `-${removed.length}`) : null,
        icon(closed ? (plan ? "right" : "down") : plan ? "down" : "down"),
      );
      const block = closed
        ? null
        : diffBlock({
            removed,
            added,
            place: item.place,
            language,
            open: ctx.expanded.has(item.id),
            onToggle: () => ctx.toggle(item.id),
            onOpen: plan ? () => ctx.openPlan?.() : () => ctx.openFile?.(input.file_path),
            openLabel: plan ? t("Open plan") : item.name === "Write" ? t("Open in editor") : t("Open diff"),
          });
      return step(dot, fileLine(verb, input.file_path, ctx, aside), block);
    }
    case "Bash":
    case "REPL":
      return step(
        dot,
        h("div.step-line", {}, h("span.verb", {}, verb), h("span.what", {}, input.description || (item.name === "REPL" ? t("Script") : String(input.command ?? "").split("\n")[0].slice(0, 80)))),
        terminal(item, ctx),
      );
    case "TodoWrite": {
      const todos = Array.isArray(input.todos) ? input.todos : [];
      return step(
        dot,
        h("div.step-line", {}, h("span.verb", {}, t("Update|tool")), h("span.what", {}, t("Todos"))),
        h(
          "div.agent-out",
          {},
          todos.map((todo) =>
            h(
              "div",
              { style: { display: "flex", gap: "8px", alignItems: "center", color: todo.status === "completed" ? "var(--muted)" : "var(--text)", textDecoration: todo.status === "completed" ? "line-through" : "none" } },
              todo.status === "completed" ? icon("check") : todo.status === "in_progress" ? h("span.dot.ring", { style: { margin: "0 3px" } }) : h("span.dot", { style: { margin: "0 4px" } }),
              todo.content || todo.activeForm || "",
            ),
          ),
        ),
      );
    }
    default: {
      const what = input.pattern || input.query || input.url || input.skill || input.name || input.path || input.file_path || "";
      return step(dot, h("div.step-line", {}, h("span.verb", {}, verb), h("span.what", {}, String(what).slice(0, 120)), input.path && input.pattern ? h("span.where", {}, relative(input.path, ctx.root)) : null));
    }
  }
}

function agent(item, ctx) {
  const open = ctx.expanded.has(item.id);
  const status = item.status === "running" ? t("Working…") : item.status === "failed" ? t("Failed|state") : t("Finished");
  return step(
    item.status === "running" ? h("span.dot.ring") : item.status === "failed" ? h("span.dot.red") : h("span.dot.green"),
    h(
      "div.step-line",
      { style: { cursor: item.output ? "pointer" : "default" }, onclick: () => item.output && ctx.toggle(item.id) },
      h("span.verb", {}, t("Agent")),
      h("span.what", {}, item.label),
      h("span.aside", {}, status, item.output ? icon(open ? "down" : "right") : null),
    ),
    open && item.output ? h("div.agent-out.prose", { html: markdown(item.output) }) : null,
  );
}

function planTitle(plan) {
  const found = String(plan).match(/^#\s+(.+)$/m);
  return found ? found[1].trim() : t("Plan");
}

function answer(item, ctx, tally) {
  const seconds = Math.round(item.duration / 1000);
  return h(
    "div.answer",
    {},
    h("div.prose", { html: markdown(item.text) }),
    h(
      "div.actions",
      {},
      h("button", { title: t("Copy"), "aria-label": t("Copy"), onclick: () => navigator.clipboard?.writeText(item.text).then(() => toast(t("Copied"))) }, icon("copy", "icon-l")),
      h("button", { title: t("Ask a follow-up"), "aria-label": t("Ask a follow-up"), onclick: () => ctx.focus?.() }, icon("bookmark", "icon-l")),
      h("span.meta", {}, tally || [seconds ? `${seconds >= 60 ? `${Math.floor(seconds / 60)}m ${seconds % 60}s` : `${seconds}s`}` : "", item.cost ? money(item.cost) : ""].filter(Boolean).join(" · ")),
    ),
  );
}

function elapsed(since) {
  const seconds = Math.max(0, Math.floor((Date.now() - since) / 1000));
  return seconds >= 60 ? `${Math.floor(seconds / 60)}m ${seconds % 60}s` : `${seconds}s`;
}

setInterval(() => {
  for (const each of document.querySelectorAll(".since[data-since]")) each.textContent = elapsed(Number(each.dataset.since));
}, 1000);

const shown = new Map();

function rewinder(item, ctx) {
  const open = ctx.menuFor === item.id;
  return h(
    `div.bubble-act${open ? ".open" : ""}`,
    {},
    h("button.icon-btn", { title: t("Rewind"), "aria-label": t("Rewind"), "aria-expanded": String(open), onclick: (event) => (event.stopPropagation(), ctx.menu(open ? null : item.id)) }, icon("undo")),
    open ? h("div.bubble-menu", { role: "menu" }, h("button.menu-row", { role: "menuitem", onclick: () => ctx.rewindTo(item) }, t("Rewind code to here"))) : null,
  );
}

function entering(card, nodes) {
  const before = shown.get(card.id);
  const now = new Set();
  for (const node of nodes) {
    const key = node.dataset.item;
    if (!key) continue;
    now.add(key);
    if (before && !before.has(key)) node.classList.add("enter");
  }
  shown.set(card.id, now);
  return nodes;
}

export function timeline(card, ctx) {
  const nodes = [];
  const items = card.items;
  const waiting = items.find((item) => item.kind === "ask" && item.status === "pending" && item.ask === "permission");
  ctx.asking = waiting?.tool || "";
  const hasAgents = items.some((item) => item.kind === "agent");
  const chips = [card.key ? h("span.ref-chip", {}, icon(card.source === "local" ? "lines" : "issue"), card.key) : null, ctx.projectName?.() ? h("span.ref-chip", {}, icon("repo"), ctx.projectName()) : null].filter(Boolean);
  const refs = chips.length ? h("div.refs", {}, chips) : null;
  const opener = items.find((item) => item.kind !== "note");
  if (opener?.kind !== "user" && !ctx.plain) nodes.push(h("div.bubble", {}, refs, card.title, shownImages(card, card.images)));
  let previousStep = false;
  items.forEach((item, index) => {
    const from = nodes.length;
    place(item, index);
    nodes.slice(from).forEach((added, at) => (added.dataset.item ||= `${item.id}:${at}`));
  });
  function place(item, index) {
    let node = null;
    switch (item.kind) {
      case "user":
        node = h("div.bubble", {}, item === opener && !ctx.plain ? refs : null, item.text, shownImages(card, item.images, !item.text), item.checkpoint && ctx.rewindTo ? rewinder(item, ctx) : null);
        previousStep = false;
        nodes.push(node);
        return;
      case "text": {
        if (repeated(items, index)) return;
        if (card.state === "running" && index === items.length - 1) {
          nodes.push(h("div.streaming.prose", { html: markdown(item.text) }));
          previousStep = false;
          return;
        }
        node = step(h("span.dot"), h("div.prose", { html: markdown(item.text) }));
        node.classList.add("said");
        break;
      }
      case "tool":
        if (HIDDEN.has(item.name) && !(item.name === "Agent" && !hasAgents)) return;
        node = tool(item, ctx);
        break;
      case "agent":
        node = agent(item, ctx);
        break;
      case "plan": {
        const after = items.slice(index + 1);
        const nextPlan = after.findIndex((each) => each.kind === "plan");
        const verdict = (nextPlan < 0 ? after : after.slice(0, nextPlan)).find((each) => each.kind === "verdict");
        const status = verdict ? (verdict.approved ? h("span.aside", {}, t("Approved")) : h("span.aside", {}, h("span.pill", {}, t("Kept planning")))) : nextPlan >= 0 ? h("span.aside", {}, t("Revised")) : null;
        node = step(
          verdict ? h(verdict.approved ? "span.dot.green" : "span.dot.hollow") : nextPlan >= 0 ? h("span.dot.hollow") : h("span.dot.target"),
          h("div.step-line", {}, h("span.verb", {}, t("Plan")), h("span.file", { onclick: () => ctx.openPlan?.() }, planTitle(item.plan)), status),
          verdict?.comments?.length ? h("div.comments-box", {}, h("h4", {}, t("Comments ({})", verdict.comments.length)), commentList(verdict.comments)) : null,
        );
        break;
      }
      case "verdict": {
        if (items.slice(0, index).some((each) => each.kind === "plan")) return;
        nodes.push(h("div.bubble", {}, item.said));
        previousStep = false;
        return;
      }
      case "result":
        previousStep = false;
        nodes.push(answer(item, ctx, tallyOf(items, index)));
        return;
      case "ask": {
        if (item.status === "pending" || item.ask === "review") return;
        const line = askedLine(item, ctx.root);
        if (!line) return;
        node = step(h(`span.dot${item.status === "expired" ? ".red" : ""}`), h("div.step-line", {}, ...line));
        break;
      }
      case "note":
        nodes.push(h("div.notice", {}, "– ", item.text));
        return;
      case "console":
        if (tallyOf(items, index + 1)) return;
        nodes.push(consoleOutput(item));
        previousStep = false;
        return;
      case "dialog":
        return;
      case "error":
        nodes.push(h("div.notice.error", {}, item.text));
        previousStep = false;
        return;
    }
    if (!node) return;
    if (previousStep) node.classList.add("joined");
    previousStep = true;
    nodes.push(node);
  }
  if (card.state === "running") {
    const last = items[items.length - 1];
    const busy = last?.kind === "tool" || last?.kind === "agent";
    nodes.push(
      h(
        "div.working",
        {},
        h("span.working-mark", {}, h("i"), h("i"), h("i")),
        h("span.label", {}, busy ? t("Working...") : t("Thinking...")),
        busy && card.startedAt ? h("span.since", { "data-since": String(card.startedAt) }, elapsed(card.startedAt)) : null,
      ),
    );
  }
  return entering(card, nodes);
}

export { planTitle };
