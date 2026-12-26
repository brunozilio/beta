import { FILLED, STAGES, columnsOf } from "./cardview.js";
import { brandOf } from "./logos.js";
import { alone, readingName } from "./models.js";
import { conflicted, delivering, eventOf, cleared, doubts, emptied, finishing, fixingOf, hollow, inReview, isOpen, lapOf, merged, pullNext, pullsOf, readingNow, unopened } from "./pulls.js";
import { made, madeAnchors, madeReach, madeStages } from "./made.js";
import { ofSquad } from "./squad.js";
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

const shipping = (card) => delivering(card) && !inReview(card);

export function reachOf(card) {
  if (made(card)) return madeReach(card);
  if ((card.pull?.state === "MERGED" && card.column !== "working") || shipping(card)) return STAGES.length - 1;
  return Math.max(0, STAGES.findIndex((spec) => spec.id === card.column));
}

export function planSteps(plan) {
  return String(plan || "")
    .split("\n")
    .map((line) => line.match(/^(?:\d+[.)]|[-*])\s+(.+)$/)?.[1])
    .filter(Boolean)
    .map(stepTitle);
}

const TITLE = 60;

export function stepTitle(text) {
  const bold = text.match(/^(\*\*|__)(.+?)\1/)?.[2];
  const before = text.match(/^([^:`]+):\s/)?.[1];
  const title = bold || (before?.length <= TITLE ? before : "") || text;
  const plain = title.replace(/\*\*|__|`/g, "").trim();
  if (!bold && title === text) return plain;
  return plain.replace(/[.:;,]+$/, "").replace(/\s*\([^()]*\)$/, "").trim() || plain;
}

export function plannedSteps(card) {
  const steps = lastOf(card.items || [], "plan")?.outline?.steps;
  const outlined = Array.isArray(steps) ? steps.filter((each) => typeof each === "string" && each.trim()) : [];
  return outlined.length ? outlined.map((text) => stepTitle(text.trim())) : planSteps(card.plan);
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

export const BRIEF = "brief";

export function anchorsOf(card) {
  if (made(card)) return madeAnchors(card);
  const items = card.items;
  const plan = items.find((item) => item.kind === "plan");
  const approved = lastOf(items, "verdict", (item) => item.approved);
  const after = approved ? items[items.indexOf(approved) + 1] : null;
  const building = reachOf(card) >= 2 && !plan ? items[0] : null;
  return { brief: BRIEF, plan: plan?.id || null, build: (after || building)?.id || null, review: null, shipped: null };
}

const pulled = (card, event) => lastOf(lapOf(card), "pull", (item) => item.event === event)?.id || null;

export function momentOf(card, stageId) {
  if (made(card)) return madeAnchors(card)[stageId];
  const moments = { ...anchorsOf(card), review: pulled(card, "opened"), shipped: pulled(card, "merged") || (shipping(card) ? pulled(card, "opened") : null) };
  const order = Object.keys(moments);
  return order.slice(order.indexOf(stageId)).map((each) => moments[each]).find(Boolean) || null;
}

const step = (name, state, item = null) => ({ name, state, item });

function briefStage(card, when, live) {
  const state = when === "past" ? "done" : live === "work" || live === "fail" ? live : "need";
  return [step(t("Write brief"), state, BRIEF)];
}

function planStage(card, when, live) {
  const first = card.items.find((item) => item.kind === "plan");
  const last = lastOf(card.items, "plan");
  const verdict = lastOf(card.items, "verdict", (item) => item.approved);
  const drafted = when === "past" || Boolean(card.plan) || Boolean(first);
  const drafting = when === "now" && (live === "work" || live === "fail") ? live : "todo";
  const accepted = when === "past" || card.planState === "accepted";
  const pending = when === "now" && card.planState === "pending";
  return [
    step(t("Draft plan"), drafted ? "done" : drafting, first?.id || null),
    step(t("Approve plan"), accepted ? "done" : pending ? "need" : "todo", (verdict || (pending ? last : null))?.id || null),
  ];
}

function closing(card, todos) {
  if (card.state !== "idle" || todos.at(-1)?.status !== "in_progress") return false;
  const items = card.items || [];
  const told = items.findLastIndex((item) => item.kind === "tool" && item.name === "TodoWrite");
  const after = items.slice(told + 1).filter((item) => item.kind === "result" || item.kind === "error");
  return after.at(-1)?.kind === "result" && todos.slice(0, -1).every((todo) => todo.status === "completed");
}

export function progressOf(card) {
  const todos = todosOf(card.items || []);
  const states = { completed: "done", in_progress: closing(card, todos) ? "done" : liveState(card) };
  return todos.map((todo) => step(todo.name, states[todo.status] || "todo", todo.item));
}

function buildStage(card, when) {
  const steps = progressOf(card);
  if (!steps.length) return plannedSteps(card).map((name) => step(name, when === "past" ? "done" : "listed"));
  return steps.map((each) => ({ ...each, state: when === "past" ? "done" : when === "next" && each.state !== "done" ? "todo" : each.state }));
}

export function opinionStep(card) {
  if (!card.gate || !card.opinion) return [];
  const told = (state) => [{ ...step(readingName(card.opinion), state), brand: alone(card.opinion) ? brandOf(card.opinion.model) : "" }];
  if (readingNow(card)) return told("work");
  if (card.opinion.state === "failed") return told("fail").map((each) => ({ ...each, again: true }));
  if (doubts(card)) return told("need");
  return cleared(card) ? told("done") : [];
}

function reviewStage(card, when) {
  const pull = card.pull;
  if (shipping(card)) return [step(t("Review clusters"), "todo")];
  const over = pull?.state === "MERGED" || when === "past";
  const reading = when === "now" && (pull?.state === "OPEN" || unopened(card)) && !(card.gate && readingNow(card)) ? "need" : "todo";
  const checks = when === "now" && pull?.checks === "failing" ? "fail" : "todo";
  const opened = pull ? [step(t("Open pull request"), "done", pulled(card, "opened"))] : [];
  if (when !== "next" && emptied(card)) return [...opened, step(t("No changes to deliver"), when === "now" && hollow(card) ? "need" : "done")];
  return [...opened, ...(when === "next" ? [] : opinionStep(card)), step(t("Review clusters"), over ? "done" : reading), ...(pull ? [step(t("Approve"), over ? "done" : checks)] : [])];
}

export function deploysOf(card) {
  const last = new Map();
  for (const item of lapOf(card)) if (item.kind === "pull" && (item.event === "deployed" || item.event === "deployFailed")) last.set(`${item.repo || ""}/${item.environment}`, item);
  return [...last.values()];
}

function deploying(card) {
  return Array.isArray(card.deploying) && card.deploying.some((each) => Array.isArray(each?.seen) && each.seen.some((seen) => seen?.state === "pending"));
}

function deployState(card) {
  const outcomes = deploysOf(card);
  const failed = outcomes.find((each) => each.event === "deployFailed");
  const item = (failed || outcomes[outcomes.length - 1])?.id || null;
  if (deploying(card)) return { state: "work", item };
  if (failed) return { state: "fail", item };
  if (item) return { state: "done", item };
  return { state: "todo", item: null };
}

function deploySteps(card) {
  const { state, item } = deployState(card);
  return state === "todo" ? [] : [step(t("Deploy"), state, item)];
}

function deliverySteps(card) {
  const next = pullNext(card);
  const open = pullsOf(card).filter(isOpen);
  const any = (state) => open.some((pull) => pull.checks === state);
  const checks = fixingOf(card) === "checks" ? "work" : any("failing") ? "fail" : any("pending") ? "work" : "done";
  const conflict = fixingOf(card) === "conflict" ? "work" : open.some(conflicted) ? "fail" : "";
  return [
    step(t("Pull request"), { reopen: "fail", opening: "work" }[next] || "done", pulled(card, "opened")),
    open.some((pull) => pull.checks) ? step(t("Checks"), checks, eventOf(card, "checks")?.id || null) : null,
    conflict ? step(t("Conflict"), conflict, eventOf(card, "conflict")?.id || null) : null,
    step(t("Merge"), ["merge", "review"].includes(next) ? "need" : "todo"),
    ...deploySteps(card),
  ].filter(Boolean);
}

function shipStage(card, when) {
  if (shipping(card)) return deliverySteps(card);
  const item = pulled(card, "merged");
  const proved = merged(card) || Boolean(item);
  const none = !proved && (emptied(card) || (when !== "next" && !pullsOf(card).length));
  return [...(none ? [] : [step(t("Merge"), proved ? "done" : "todo", item)]), ...deploySteps(card)];
}

function deployed(card) {
  return ["work", "fail"].includes(deployState(card).state);
}

const STEPS = { brief: briefStage, plan: planStage, build: buildStage, review: reviewStage, shipped: shipStage };

const NAMES = { shipped: () => t("Ship") };

export function countOf(steps) {
  if (steps.length < 2 || steps.some((each) => each.state === "listed")) return "";
  const at = steps.findIndex((each) => each.state !== "done");
  return `${at < 0 ? steps.length : at + 1}/${steps.length}`;
}

export function liveState(card) {
  if (card.state === "running" || finishing(card) || (card.gate && readingNow(card))) return "work";
  if (card.state === "waiting") return "need";
  if (card.state === "failed") return "fail";
  return "todo";
}

export function toneOf(card, stage) {
  const live = liveState(card);
  if (live !== "todo") return live;
  const states = new Set((stage?.steps || []).map((each) => each.state));
  return states.has("fail") ? "fail" : states.has("need") ? "need" : "";
}

const PROGRESS = { past: () => "shipped", next: () => "plan", now: (id) => (id === "shipped" ? "delivery" : id) };

const marked = (stages) => stages.map((stage) => ({ ...stage, mark: PROGRESS[stage.when](stage.id) }));

export function stagesOf(card) {
  if (made(card)) return marked(madeStages(card));
  const reach = reachOf(card);
  const live = liveState(card);
  const stages = STAGES.map((spec, index) => {
    const ended = index === reach && reach === STAGES.length - 1 && !deployed(card) && !shipping(card);
    const when = index < reach || ended ? "past" : index === reach ? "now" : "next";
    const steps = STEPS[spec.stage](card, when, live);
    return { id: spec.stage, name: (NAMES[spec.stage] || spec.name)(), when, steps, side: when === "now" ? countOf(steps) : "" };
  });
  return marked(stages);
}

export function neighbours(state, id) {
  const order = columnsOf(ofSquad(state.cards, state), { me: state.me.id, may: state.may }).flatMap((column) => column.cards);
  const at = order.findIndex((each) => each.id === id);
  if (at < 0) return { prev: null, next: null };
  return { prev: order[at - 1] || null, next: order[at + 1] || null };
}

export function changed(card, doc) {
  return Boolean(!made(card) && card?.worktree && doc?.diff && card.pull?.state !== "MERGED");
}

export function reviewState(card, doc) {
  if (made(card)) return "none";
  if (changed(card, doc)) return "ready";
  if (reachOf(card) === STAGES.length - 1) return "over";
  if (!card.worktree || typeof doc?.diff === "string") return "none";
  return doc?.diffError ? "failed" : "loading";
}
