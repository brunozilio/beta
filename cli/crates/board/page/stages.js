import { FILLED, STAGES, columnsOf } from "./cardview.js";
import { t } from "./words.js";

const PIE = 2 * Math.PI * 2;

export function stageMark(stage, size = 16) {
  const part = FILLED[stage] ?? 0;
  const whole = part === 1;
  const ring = `<circle cx="7" cy="7" r="6"${stage === "brief" ? ' stroke-dasharray="1.4 1.74"' : ""}/>`;
  const pie = `<circle cx="7" cy="7" r="2" stroke-width="4" stroke-linecap="butt" stroke-dasharray="${(whole ? 0 : part) * PIE} ${PIE}" transform="rotate(-90 7 7)"/>`;
  const full = whole ? '<circle cx="7" cy="7" r="6.75" fill="currentColor" stroke="none"/><path class="stage-tick" d="M4.2 7.2l1.9 1.9 3.8-4.1" stroke-width="1.6"/>' : "";
  const holder = document.createElement("span");
  holder.innerHTML = `<svg class="stage ${stage}" width="${size}" height="${size}" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ring + pie + full}</svg>`;
  return holder.firstElementChild;
}

export function reachOf(card) {
  if (card.pull?.state === "MERGED") return STAGES.length - 1;
  return Math.max(0, STAGES.findIndex((spec) => spec.id === card.column));
}

export function planSteps(plan) {
  return String(plan || "")
    .split("\n")
    .map((line) => line.match(/^(?:\d+[.)]|[-*])\s+(.+)$/)?.[1])
    .filter(Boolean)
    .map((text) => text.replace(/\*\*|__|`/g, "").trim());
}

export function todosOf(items) {
  const firstSeen = new Map();
  let last = [];
  for (const item of items) {
    if (item.kind !== "tool" || item.name !== "TodoWrite" || !Array.isArray(item.input?.todos)) continue;
    last = item.input.todos;
    for (const todo of last) {
      const name = todo.content || todo.activeForm || "";
      if (todo.status !== "pending" && !firstSeen.has(name)) firstSeen.set(name, item.id);
    }
  }
  return last.map((todo) => {
    const name = todo.content || todo.activeForm || "";
    return { name, status: todo.status, item: firstSeen.get(name) || null };
  });
}

function lastOf(items, kind, wanted = () => true) {
  for (let index = items.length - 1; index >= 0; index -= 1) if (items[index].kind === kind && wanted(items[index])) return items[index];
  return null;
}

export function anchorsOf(card) {
  const items = card.items;
  const plan = items.find((item) => item.kind === "plan");
  const approved = lastOf(items, "verdict", (item) => item.approved);
  const after = approved ? items[items.indexOf(approved) + 1] : null;
  const building = reachOf(card) >= 2 && !plan ? items[0] : null;
  return { brief: items[0]?.id || null, plan: plan?.id || null, build: (after || building)?.id || null, review: null, shipped: null };
}

function planStage(card, when, live) {
  const shown = lastOf(card.items, "plan");
  const pending = card.planState === "pending" && when === "now";
  const done = when === "past" || card.planState === "accepted";
  const steps = planSteps(card.plan).map((name) => ({ name, state: done ? "done" : "todo", item: shown?.id || null }));
  if (!steps.length && when === "now" && card.state === "running") steps.push({ name: t("Writing the plan"), state: live, item: null });
  return { steps, side: pending ? "wait" : "" };
}

function buildStage(card, when, live) {
  const todos = todosOf(card.items);
  const steps = todos.map((todo) => ({
    name: todo.name,
    item: todo.item,
    state: when === "past" || todo.status === "completed" ? "done" : when === "next" ? "todo" : todo.status === "in_progress" ? live : "todo",
  }));
  const done = steps.filter((each) => each.state === "done").length;
  return { steps, side: when === "now" && steps.length ? `${done}/${steps.length}` : "" };
}

function pullStep(pull, when) {
  if (pull.state === "MERGED") return { name: t("Merged"), state: "done" };
  if (pull.state === "CLOSED") return { name: t("Closed"), state: "todo" };
  if (when === "past") return { name: t("In review"), state: "done" };
  if (pull.checks === "failing") return { name: t("Checks failing"), state: "fail" };
  if (pull.checks === "pending") return { name: t("Checks running"), state: "work" };
  return { name: t("In review"), state: "need" };
}

function reviewStage(card, when) {
  if (!card.pull) return { steps: [], side: "" };
  const opened = { name: t("Pull request #{}", card.pull.number), state: "done", item: null };
  return { steps: [opened, { ...pullStep(card.pull, when), item: null }], side: "" };
}

function shipStage(card, when) {
  if (when !== "now") return { steps: [], side: "" };
  return { steps: [{ name: card.pull?.state === "MERGED" ? t("Merged") : t("Done|column"), state: "done", item: null }], side: "" };
}

export function liveState(card) {
  if (card.state === "running") return "work";
  if (card.state === "waiting") return "need";
  if (card.state === "failed") return "fail";
  return "todo";
}

export function stagesOf(card) {
  const reach = reachOf(card);
  const live = liveState(card);
  return STAGES.map((spec, index) => {
    const when = index < reach || (index === reach && reach === STAGES.length - 1) ? "past" : index === reach ? "now" : "next";
    const parts =
      spec.stage === "plan"
        ? planStage(card, when, live)
        : spec.stage === "build"
          ? buildStage(card, when, live)
          : spec.stage === "review"
            ? reviewStage(card, when)
            : spec.stage === "shipped"
              ? shipStage(card, index === reach ? "now" : when)
              : { steps: [], side: "" };
    return { id: spec.stage, name: spec.name(), when, ...parts };
  });
}

export function neighbours(cards, id) {
  const order = columnsOf(cards).flatMap((column) => column.cards);
  const at = order.findIndex((each) => each.id === id);
  if (at < 0) return { prev: null, next: null };
  return { prev: order[at - 1] || null, next: order[at + 1] || null };
}

export function changed(card, doc) {
  return Boolean(card?.worktree && doc?.diff);
}
