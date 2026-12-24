import { queued } from "./lanes.js";
import { ago, h, icon, relative } from "./dom.js";
import { createStream } from "./stream.js";
import { createAnswering } from "./answering.js";
import { agentRows } from "./agentitems.js";
import { agentView } from "./agentview.js";
import { api, attempt, card as cardOf, hopTask, mayOn, open, state, toast } from "./app.js";
import { timeline } from "./timeline.js";
import { asideOf, slideIn } from "./aside.js";
import { createLive } from "./live.js";
import { createPullBlock } from "./pullblock.js";
import { said } from "./cardview.js";
import { approvable, made } from "./made.js";
import { createPiece } from "./piece.js";
import { FIXES, fixNow } from "./pulls.js";
import { askFix, openPull } from "./mergeway.js";
import { createProgress } from "./taskprogress.js";
import { createChanges } from "./changes.js";
import { docOf, linesOf, loadDiff as fetchDiff } from "./diffs.js";
import { pendingAsk } from "./asking.js";
import { closeDialog, dialogCard, pendingDialog, pickByKey } from "./dialogs.js";
import { taskStep } from "./nextstep.js";
import { lacking } from "./lastmodels.js";
import { steersItself, typing } from "./rail.js";
import { BRIEF, anchorsOf, changed, momentOf, reachOf, stagesOf } from "./stages.js";
import { nodesByItem } from "./explored.js";
import { retry } from "./inboxitem.js";
import { escStop, stopTask } from "./halting.js";
import { toFront } from "./waitline.js";
import { drawingKey } from "./drawing.js";
import { draftOn, judge, planOf, planWaits } from "./planbar.js";
import { annotated } from "./plandoc.js";
import { askModel } from "./askmodel.js";
import { investigate } from "./investigating.js";
import { focusDock } from "./composer.js";
import { planKey } from "./dock.js";
import { done, startTask, taskActions } from "./taskmenu.js";
import { keepPlace } from "./pinned.js";
import { covered, receipt, receiptOf } from "./receipt.js";
import { parse } from "./patch.js";
import { changedPlan } from "./planedit.js";
import { partly } from "./tasksync.js";
import { many, t } from "./words.js";
import { slot } from "./slots.js";
import { findingActs } from "./findingacts.js";
import { waitingOf } from "./opinion.js";
import { jobOf } from "./apart.js";
import { endPart, jobView, partKey } from "./apartview.js";
import "./taskfill.js";

const still = window.matchMedia("(prefers-reduced-motion: reduce)");
const LOCK = 700;

export function mountSession(root, id, pane, tools) {
  const view = docOf(id);
  const editing = () => Boolean(draftOn(current())) && current().planState === "pending";
  const stream = createStream({ repaint: () => update(), editing, still: () => view.rewind, scrolled: () => spy() });
  const { scroller, inner, follow } = stream;
  const centre = h("section.task-centre", { tabindex: "-1", "aria-label": t("Conversation") }, scroller);
  const changes = createChanges({ refresh: () => loadDiff(true), review: () => pane.stage("review"), sized: true, lines: linesOf(id) });
  const progress = createProgress((item) => (pane.settle(), pick(item)));
  const piece = createPiece({ id });
  const approval = h("button.btn.primary.piece-approve", { type: "button", hidden: true, onclick: () => done(id) }, t("Approve"));
  tools.append(approval);
  const pulled = createPullBlock({ id, read: () => pane.reading.counted(), onReview: () => pane.stage("review") });
  changes.element.append(pulled.element);
  root.append(centre, changes.sash, changes.element);
  changes.element.hidden = true;
  changes.sash.hidden = true;
  pane.side({
    edge: "end",
    element: changes.element,
    get show() {
      return made(current()) ? t("Show result") : t("Show changes");
    },
    get hide() {
      return made(current()) ? t("Hide result") : t("Hide changes");
    },
  });

  const current = () => cardOf(id);
  const may = () => mayOn(current());
  let lock = 0;
  let received = "";
  let painted = false;
  let rising = false;
  let settled = view.diff !== null;
  let begun = "";
  const live = createLive({ card: current, load: () => loadDiff(true) });
  const fresh = () => current()?.worktree && loadDiff(true);
  pane.menu(() => taskActions(id, start));

  async function start() {
    if (inner.contains(document.activeElement)) document.activeElement.blur();
    await startTask(id);
  }

  function startOf(card) {
    if (!may().drive || card.column !== "backlog") return null;
    return { run: start, disabled: !card.project || card.state === "running" };
  }

  function lack(card) {
    const found = may().drive ? lacking(card, state) : null;
    if (!found) return null;
    const connects = found.kind === "account" && state.may.manage;
    const connect = connects ? () => open({ name: "settings", id: "accounts", act: `connect:${found.provider}` }) : null;
    return { ...found, connect, choose: () => askModel(id, again) };
  }

  async function again() {
    const needs = lack(current());
    if (needs) return (needs.connect || needs.choose)();
    view.halted = false;
    if (await retry({ card: current() })) toast(t("Retrying"));
  }

  async function halt() {
    if (!(await attempt(() => api("POST", `/api/cards/${id}/stop`)))) return;
    view.halted = true;
    toast(t("Task stopped"));
    update();
  }

  const answers = createAnswering({ id, view, current, root: () => ctx.root, update: () => update(), paint: () => paintStream(current()) });
  let beside = null;

  const leave = () => open({ name: "card", id, look: "activity" });
  const partOf = () => (state.view.id === id && state.view.look !== "review" ? state.view.part : null);

  function turnPart(card) {
    const part = partOf();
    if (partKey(part) === partKey(beside?.part)) return beside?.view.update(card);
    const held = beside?.view.element.contains(document.activeElement);
    beside?.view.stop();
    beside?.view.destroy?.();
    beside?.view.element.remove();
    beside = null;
    scroller.hidden = false;
    if (!part) return held && centre.focus({ preventScroll: true });
    const agent = part.kind === "agent";
    if (agent ? !agentRows(card, part.id).length : !jobOf(card, part.id)) return void setTimeout(leave, 0);
    const view = (agent ? agentView : jobView)(id, part, { onBack: leave, onEnd: () => attempt(() => endPart(id, part)), lent: ctx });
    beside = { part, view };
    scroller.hidden = true;
    centre.append(view.element);
    view.update(card);
    view.start();
    view.focus();
  }

  function adopt(changed) {
    const card = current();
    if (card && changed?.id === card.id) Object.assign(card, changed);
  }

  function release() {
    if (inner.contains(document.activeElement)) document.activeElement.blur();
    update();
  }

  function answerDialog(item, body) {
    attempt(() => api("POST", `/api/cards/${id}/dialog`, { asked: item.asked, ...body }));
  }

  function lettered(event) {
    if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return false;
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    const card = current();
    if (key === "j" || key === "k") return hopTask(key === "j" ? 1 : -1), true;
    if (key === "r" && !view.rewind && pane.stage("review")) return true;
    if (key === "Enter" && enter(card)) return true;
    if (card && drawingKey(card, key, view.expanded)) return true;
    if (answers.menuOf(card) && !pendingDialog(card)) return answers.pressed(key, card);
    if (!card || !planWaits(card)) return false;
    const wanted = planKey(key, may());
    if (wanted === "accept") judge(id, "accept");
    if (wanted === "keep") focusDock();
    return Boolean(wanted);
  }

  function enter(card) {
    if (!card || document.activeElement?.closest?.("button, a, [role='tab']")) return false;
    if (card.state === "failed" && may().drive && !view.halted && !pendingAsk(card) && !fixNow(card)) return again(), true;
    const begin = !card.items.length && startOf(card);
    if (begin && !begin.disabled) return begin.run(), true;
    return false;
  }

  function onKey(event) {
    if (steersItself(event.key, event.target)) return;
    if (beside) {
      if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return;
      if (event.key === "Escape" ? event.target.closest?.(".composer") : typing(event.target) || !beside.view.key?.(event.key.toLowerCase())) return;
      event.preventDefault();
      return event.key === "Escape" && leave();
    }
    if (view.rewind) {
      if (event.key === "Escape") return closeRewind();
      if ((event.key === "Enter" || event.key === "1") && !event.target.closest?.("textarea, input")) return rewindNow();
      if (event.key === "2") return closeRewind();
      return;
    }
    const dialog = pendingDialog(current());
    if (dialog && event.key === "Escape" && !event.target.closest?.(".composer")) {
      event.preventDefault();
      return closeDialog(dialog, (body) => answerDialog(dialog, body));
    }
    if (dialog && pickByKey(event)) return;
    if (lettered(event)) return event.preventDefault();
    const asking = pendingAsk(current());
    if (asking?.ask === "question" && !asking.drawing && event.key === "Escape" && !event.target.closest?.(".composer")) {
      event.preventDefault();
      return answers.dismiss(asking.asked);
    }
    const card = current();
    const menu = answers.menuOf(card);
    if (event.key !== "Escape" || event.defaultPrevented || event.target.closest?.(".composer")) return;
    if (menu && !typing(event.target) && may().approve) return (event.preventDefault(), answers.choose(menu, "no"));
    if (menu) return;
    if (planWaits(card) && !typing(event.target) && may().approve) return draftOn(card) && changedPlan(draftOn(card)) ? undefined : judge(id, "dismiss");
    if (may().drive && (card?.state === "running" || queued(card))) escStop(id);
  }

  function waiting(card) {
    const dialog = pendingDialog(card);
    if (!may().approve && (dialog || pendingAsk(card))) return { key: "asked", lead: said(card) };
    if (dialog) return { key: `dialog-${dialog.asked}`, body: dialogCard(dialog, (body) => answerDialog(dialog, body)) };
    return answers.waiting(card);
  }

  function nodeOf(itemId) {
    if (itemId === BRIEF) return inner.querySelector(`[data-item="${BRIEF}"]`);
    const card = current();
    const from = card.items.findIndex((item) => item.id === itemId);
    if (from < 0) return null;
    return firstOf(card, from, nodesByItem(inner));
  }

  function firstOf(card, from, drawn) {
    return card.items.slice(from).map((item) => drawn.get(item.id)).find(Boolean) || null;
  }

  function scrollTo(node, behavior) {
    const top = scroller.scrollTop + node.getBoundingClientRect().top - scroller.getBoundingClientRect().top - 16;
    follow.set(false);
    lock = Date.now() + LOCK;
    scroller.scrollTo({ top: Math.max(0, top), behavior: still.matches ? "auto" : behavior });
  }

  function back() {
    leave();
    turnPart(current());
    paintStream(current());
  }

  function uncover() {
    const found = receiptOf(current());
    if (!found || view.expanded.has(found.key)) return;
    view.expanded.add(found.key);
    follow.set(false);
    paintStream(current());
  }

  function reached(itemId) {
    if (beside) back();
    uncover();
    const node = nodeOf(itemId);
    const run = node?.dataset.run;
    if (!run || view.expanded.has(run)) return node;
    view.expanded.delete(run.replace(/:open$/, ":shut"));
    view.expanded.add(run);
    follow.set(false);
    paintStream(current());
    return nodeOf(itemId);
  }

  function pick(itemId) {
    view.picked = itemId;
    const node = reached(itemId);
    pane.stages();
    if (node) light(node);
  }

  function light(node) {
    scrollTo(node, "smooth");
    node.classList.remove("lit");
    void node.offsetWidth;
    node.classList.add("lit");
  }

  function goStage(stageId) {
    if (beside) back();
    view.stage = stagesOf(current()).findIndex((stage) => stage.id === stageId);
    view.picked = null;
    pane.stages();
    const moment = momentOf(current(), stageId);
    const node = moment && reached(moment);
    if (node) light(node);
    else toEnd();
  }

  function anchorNodes(card) {
    const anchors = anchorsOf(card);
    const drawn = nodesByItem(inner);
    return (stageId) => {
      const itemId = anchors[stageId];
      const from = itemId ? card.items.findIndex((item) => item.id === itemId) : -1;
      return itemId === BRIEF ? drawn.get(BRIEF) : from < 0 ? null : firstOf(card, from, drawn);
    };
  }

  function spy() {
    const card = current();
    if (!card || Date.now() < lock || view.rewind) return;
    const reach = reachOf(card);
    const ids = stagesOf(card).map((stage) => stage.id);
    const edge = scroller.getBoundingClientRect().top + 48;
    let found = receiptOf(card) ? reach : 0;
    const anchorNode = anchorNodes(card);
    ids.slice(0, reach + 1).forEach((stageId, index) => {
      const node = anchorNode(stageId);
      if (node && node.getBoundingClientRect().top <= edge) found = index;
    });
    if (scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 8) found = reach;
    if (found === view.stage) return;
    view.stage = found;
    pane.stages();
  }

  function toEnd() {
    if (scroller.hidden) return;
    follow.set(true);
    lock = Date.now() + LOCK;
    scroller.scrollTo({ top: scroller.scrollHeight, behavior: still.matches ? "auto" : "smooth" });
  }

  function paintNext(card) {
    const steps = {
      answer: { label: t("Answer|verb"), run: toEnd },
      approve: { label: t("Approve"), run: () => done(id) },
      retry: { label: t("Retry"), run: again },
      start: { label: t("Plan|verb"), run: start },
      reopen: { label: t("Try again"), run: ship },
      review: { label: t("Review|verb"), run: () => pane.stage("review") },
      merge: { label: t("Merge"), run: () => pane.reveal("end") },
      conflict: { label: FIXES.conflict(), run: () => fix("conflict") },
      checks: { label: FIXES.checks(), run: () => fix("checks") },
    };
    const waits = Boolean(pendingAsk(card) || pendingDialog(card));
    pane.next?.(steps[taskStep(card, { may: may(), waiting: waits, halted: view.halted, reviewable: changed(card, view), read: pane.reading.counted() })]);
  }

  async function ship() {
    adopt(await openPull(id));
    update();
  }

  async function fix(what) {
    adopt(await askFix(id, what));
    update();
  }

  async function loadDiff(force = false) {
    if (!current()?.worktree || made(current())) return;
    if (!(await fetchDiff(id, force))) return;
    paintChanges(current());
    settled = true;
    pane.stages();
  }

  function paintApproval(card) {
    approval.hidden = !(may().drive && approvable(card)) || !scroller.isConnected || state.view.look === "review";
  }

  function paintPiece(card) {
    piece.update(card);
    changes.update({ diff: view.diff, lead: piece.element, bare: true, wide: true });
  }

  function paintChanges(card) {
    const summary = card ? slot("summary", { card }) : null;
    const shown = asideOf(card, view);
    if (shown === "piece") settled = true;
    if (card?.worktree && !made(card) && view.diff === null && !view.diffError && !view.diffAt) loadDiff(true);
    if (shown === "piece") paintPiece(card);
    else if (shown) {
      progress.paint(card);
      pulled.update();
      changes.update({ diff: view.diff, error: view.diffError, reviewable: changed(card, view) && !pulled.reviews(), lead: progress.element, foot: [summary].filter(Boolean), bare: shown !== "files", live: card.state === "running" });
    }
    if (changes.element.hidden === !shown) return;
    const show = () => {
      changes.element.hidden = !shown;
      changes.sash.hidden = !shown;
      pane.sides();
    };
    if (!settled || !scroller.offsetParent) return show();
    slideIn({ inner, side: changes.element, still: still.matches || !shown }, () => (follow.still() ? keepPlace(scroller, inner, show) : show()));
    follow.settle();
  }

  function openFile(path) {
    pane.reveal("end");
    changes.show(relative(String(path || ""), ctx.root));
  }

  let acting = "";
  async function act(name, work, told) {
    if (acting) return;
    acting = name;
    paintStream(current());
    const done = await attempt(work);
    acting = "";
    const said = done && told();
    if (said) toast(said);
    if (done?.id === id) Object.assign(current(), done);
    update();
  }

  const found = findingActs({ id, act, count: () => waitingOf(current()?.opinion).length });
  const finding = {
    deps: (item) => {
      const { threads, opinion, state: now } = current();
      const own = new Set((item.findings || []).map((each) => each.thread));
      return [JSON.stringify((threads || []).filter((each) => own.has(each.id))), opinion?.id === item.opinion, now === "running", acting, item.at ? ago(item.at) : ""];
    },
    of: (item, card) => ({
      threads: card.threads || [],
      latest: card.opinion?.id === item.opinion,
      running: card.state === "running",
      drive: Boolean(may().drive),
      busy: Boolean(acting),
      onFinding: found.run,
      onAll: found.all,
      onReveal: (each) => reviewFile(each.path, { node: `rv-thread-${each.thread || `finding:${each.id}`}`, at: `${each.side}:${each.line}` }),
    }),
  };

  function reviewFile(path, place = {}) {
    if (!parse(view.diff || "").some((file) => file.path === path)) return toast(t("No changes left in this file"));
    view.reviewing = { path, ...place };
    if (pane.stage("review")) return;
    delete view.reviewing;
    openFile(path);
  }

  function judged(card, nodes) {
    if (!planWaits(card) || !may().drive) return;
    const plan = planOf(card);
    annotated(nodes.find((each) => each.dataset.item === `${plan?.id}:0`), view, release);
  }

  function receive(found) {
    const key = found?.key || "";
    const reading = painted && !follow.on();
    painted = true;
    if (key === received) return;
    if (!found) follow.on() || follow.set(!view.expanded.has(received));
    else if (reading) view.expanded.add(key);
    else follow.set(false);
    rising = Boolean(found) && !reading;
    received = key;
  }

  function withReceipt(card, found, nodes) {
    if (view.sealed?.key !== found.key && inner.offsetParent) view.sealed = { key: found.key, at: Date.now() };
    const open = view.expanded.has(found.key);
    const elapsed = view.sealed?.key === found.key ? Date.now() - view.sealed.at : undefined;
    return [receipt(card, found, { open, elapsed, toggle: ctx.toggle }), ...covered(nodes, found, open)];
  }

  function begin(card) {
    const plan = planWaits(card) ? planOf(card) : null;
    if (!follow.on() || !plan || plan.id === begun || !scroller.offsetParent) return;
    begun = plan.id;
    const node = nodeOf(plan.id);
    if (!node || node.offsetHeight <= scroller.clientHeight - 200) return;
    scrollTo(node, "auto");
    const at = scroller.scrollTop;
    document.fonts?.ready.then(() => scroller.scrollTop === at && nodeOf(plan.id) && scrollTo(nodeOf(plan.id), "auto"));
  }

  function paintStream(card, turning = false) {
    if (scroller.hidden || stream.waits()) return;
    const rewinding = view.rewind ? [rewindCard()] : null;
    const found = rewinding ? null : receiptOf(card);
    if (!rewinding) receive(found);
    const drawn = rewinding || timeline(card, ctx);
    const nodes = found ? withReceipt(card, found, drawn) : drawn;
    if (!rewinding) judged(card, nodes);
    stream.draw(nodes, { turning, fixed: Boolean(rewinding) });
    begin(card);
    if (!rising || !scroller.offsetParent) return;
    scroller.scrollTop = 0;
    rising = false;
  }

  function closeRewind() {
    view.rewind = null;
    update();
  }

  async function rewindTo(item) {
    const card = current();
    view.rewind = { item, files: null };
    update();
    const loaded = await attempt(() => api("GET", `/api/cards/${card.id}/rewind?item=${encodeURIComponent(item.id)}`));
    if (!loaded || view.rewind?.item !== item) return closeRewind();
    view.rewind.files = loaded.files;
    update();
  }

  async function rewindNow() {
    const card = current();
    const chosen = view.rewind;
    if (!chosen?.files || chosen.busy) return;
    chosen.busy = true;
    update();
    const rewound = await attempt(() => api("POST", `/api/cards/${card.id}/rewind`, { item: chosen.item.id }));
    if (rewound?.id === card.id) Object.assign(card, rewound);
    view.rewind = null;
    follow.set(true);
    update();
  }

  function rewindCard() {
    const { item, files, busy } = view.rewind;
    const added = (files || []).reduce((sum, file) => sum + file.removed, 0);
    const removed = (files || []).reduce((sum, file) => sum + file.added, 0);
    const summary = !files
      ? h("div.rw-sum", {}, t("Loading…"))
      : files.length
        ? h("div.rw-sum", {}, h("span.plus", {}, `+${added}`), " ", h("span.minus", {}, `-${removed}`), ` · ${many("{} file", "{} files", files.length)}`)
        : h("div.rw-sum", {}, t("No changes since this message"));
    return h(
      "div.rewind-card",
      { role: "dialog", "aria-label": t("Rewind code") },
      h("h2", {}, t("Rewind code")),
      h("div.rw-quote", {}, item.text),
      summary,
      files?.length ? h("div.rw-files", {}, files.map((file) => h("div", {}, file.path))) : null,
      files?.length ? h("div.rw-warn", {}, icon("warn"), h("span", {}, t("Later edits to these files are lost. Other files stay."))) : null,
      h(
        "div.choices",
        {},
        h(`button.choice${busy ? "" : ".on"}`, { disabled: !files?.length || busy, onclick: rewindNow }, h("span.num", {}, "1"), h("span.choice-text", {}, busy ? t("Rewinding...") : t("Rewind"))),
        h("button.choice", { onclick: closeRewind }, h("span.num", {}, "2"), h("span.choice-text", {}, t("Cancel"))),
      ),
    );
  }

  const ctx = {
    waiting,
    start: startOf,
    get retry() {
      return may().drive ? again : null;
    },
    get line() {
      return may().drive ? { front: () => toFront(id), out: () => stopTask(id) } : null;
    },
    lack,
    choose: () => askModel(id, again),
    investigate: () => investigate(current()),
    halt: () => halt(),
    get halted() {
      return Boolean(view.halted);
    },
    get rewindTo() {
      const card = current();
      return may().drive && !made(card) && card?.worktree && card.state !== "running" ? rewindTo : null;
    },
    get root() {
      return current()?.worktree || current()?.repo || "";
    },
    expanded: view.expanded,
    ...stream.lent,
    people: () => state.people,
    toggle: stream.toggles(view.expanded, () => paintStream(current(), true)),
    openAgent: (thread) => open({ name: "card", id, look: "activity", part: { kind: "agent", id: thread } }),
    openPlan: () => {
      const plan = planOf(current());
      if (plan) pick(plan.id);
    },
    openFile,
    reviewFile: (path) => reviewFile(path),
    finding,
    review: () => pane.stage("review"),
    merge: () => pane.reveal("end"),
  };

  let lastState = "";
  function update() {
    const card = current();
    if (partly(card)) return;
    const reach = reachOf(card);
    if (view.stage < 0 || (view.stage === view.reach && reach !== view.reach)) view.stage = reach;
    view.reach = reach;
    if (card.worktree && lastState === "running" && card.state !== "running") loadDiff(true);
    else if (card.worktree) live.heard(!lastState);
    if (card.state !== lastState && card.state !== "failed") view.halted = false;
    lastState = card.state;
    turnPart(card);
    paintStream(card);
    paintNext(card);
    paintApproval(card);
    paintChanges(card);
  }

  function hide() {
    beside?.view.stop();
    approval.hidden = true;
    live.stop();
    document.removeEventListener("keydown", onKey);
    window.removeEventListener("focus", fresh);
  }

  return {
    centre,
    goStage,
    pick,
    update,
    show: () => {
      lock = Date.now() + LOCK;
      document.addEventListener("keydown", onKey);
      window.addEventListener("focus", fresh);
      beside?.view.start();
    },
    hide,
    destroy: () => {
      hide();
      beside?.view.destroy?.();
      stream.stop();
      changes.destroy();
      piece.end();
      approval.remove();
    },
  };
}
