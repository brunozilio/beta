import { h, icon, replace, relative } from "./dom.js";
import { api, attempt, card as cardOf, state, toast } from "./app.js";
import { timeline } from "./timeline.js";
import { asideOf, slideIn } from "./aside.js";
import { createFollow, growth } from "./follow.js";
import { createChanges } from "./changes.js";
import { docOf, linesOf, loadDiff as fetchDiff } from "./diffs.js";
import { allowedSaid, answersOf, pendingAsk, permissionInline, permissionMenu, questionCard } from "./asking.js";
import { closeDialog, dialogCard, pendingDialog, pickByKey } from "./dialogs.js";
import { folding } from "./sash.js";
import { taskStep } from "./nextstep.js";
import { steersItself, typing } from "./rail.js";
import { offerFor } from "./rules.js";
import { BRIEF, anchorsOf, changed, momentOf, neighbours, reachOf, stagesOf } from "./stages.js";
import { nodesByItem } from "./explored.js";
import { retry } from "./inboxitem.js";
import { judgeable, verdictKey, verdictOf } from "./verdict.js";
import { startTask, taskActions } from "./taskmenu.js";
import { keepPlace, nearby } from "./pinned.js";
import { covered, receipt, receiptOf } from "./receipt.js";
import { keepFocus } from "./reviewstep.js";
import { parse } from "./patch.js";
import { editsOf, changedPlan, emptied } from "./planedit.js";
import { many, t } from "./words.js";
import { slot } from "./slots.js";
import "./taskfill.js";

const still = window.matchMedia("(prefers-reduced-motion: reduce)");
const LOCK = 700;

function lastPlan(card) {
  for (let index = card.items.length - 1; index >= 0; index -= 1) if (card.items[index].kind === "plan") return card.items[index];
  return null;
}

export function mountSession(root, id, pane) {
  const view = docOf(id);
  const scroller = h("div.timeline");
  const inner = h("div.timeline-inner");
  scroller.append(inner);
  const centre = h("section.task-centre", { tabindex: "-1", "aria-label": t("Conversation") }, scroller);
  const changesFold = folding("changes", () => changes.element);
  const changes = createChanges({ refresh: () => loadDiff(true), review: () => pane.stage("review"), sized: true, shut: changesFold.shut, onShut: changesFold.onShut, lines: linesOf(id) });
  changesFold.paint();
  root.append(centre, changes.sash, changes.element);
  changes.element.hidden = true;
  changes.sash.hidden = true;
  changes.sash.dataset.show = t("Show changes");
  pane.side({ edge: "end", element: changes.element, fold: changesFold, show: t("Show changes"), hide: t("Hide changes") });

  const current = () => cardOf(id);
  const follow = createFollow(scroller);
  let lock = 0;
  let received = "";
  let painted = false;
  let rising = false;
  let settled = view.diff !== null;
  let begun = "";
  scroller.addEventListener("scroll", () => {
    follow.heard();
    spy();
  });
  const grow = new ResizeObserver(() => view.rewind || follow.settle());
  grow.observe(inner);
  const fresh = () => current()?.worktree && loadDiff(true);
  pane.menu(() => taskActions(id, start));

  async function start() {
    if (inner.contains(document.activeElement)) document.activeElement.blur();
    await startTask(id);
  }

  function startOf(card) {
    if (!state.may.drive || card.column !== "backlog") return null;
    return { run: start, disabled: !card.project || card.state === "running" };
  }

  async function again() {
    view.halted = false;
    if (await retry({ card: current() })) toast(t("Retrying"));
  }

  async function halt() {
    if (!(await attempt(() => api("POST", `/api/cards/${id}/stop`)))) return;
    view.halted = true;
    toast(t("Task stopped"));
    update();
  }

  function adopt(changed) {
    const card = current();
    if (card && changed?.id === card.id) Object.assign(card, changed);
  }

  function draft() {
    const plan = lastPlan(current());
    return plan && view.planning?.item === plan.id ? view.planning : null;
  }

  async function choosePlan(choice, text = "") {
    const card = current();
    if (!card || card.planState !== "pending" || view.judging || (choice === "accept" && emptied(draft()))) return;
    const comments = view.comments || [];
    view.judging = true;
    try {
      if (choice === "keep") {
        if (!text && !comments.length) return;
        if (!(await attempt(() => api("POST", `/api/cards/${id}/plan`, { choice, feedback: text, comments, ...editsOf(draft()) })))) return;
      } else adopt(await attempt(() => api("POST", `/api/cards/${id}/plan`, { choice, ...(choice === "accept" ? editsOf(draft()) : {}) })));
      view.feedback = "";
      view.comments = [];
      view.keeping = false;
    } finally {
      view.judging = false;
      release();
    }
  }

  function release() {
    if (inner.contains(document.activeElement)) document.activeElement.blur();
    update();
  }

  function keepPlanning() {
    view.keeping = true;
    update();
    inner.querySelector(".verdict-input")?.focus();
  }

  function planShown(card) {
    return card.planState === "pending" && card.state !== "running" && !pendingAsk(card) && !pendingDialog(card);
  }

  function answerDialog(item, body) {
    attempt(() => api("POST", `/api/cards/${id}/dialog`, { asked: item.asked, ...body }));
  }

  async function reply(asked, body) {
    view.feedback = "";
    const asking = pendingAsk(current());
    const answered = await attempt(() => api("POST", `/api/cards/${id}/answer`, { asked, ...body }));
    adopt(answered);
    if (answered && asking?.ask === "permission" && body.choice !== "instead") toast(allowedSaid(asking, body.choice));
  }

  function activeMenu(card) {
    const asking = card ? pendingAsk(card) : null;
    if (asking?.ask !== "permission") return null;
    return { key: `ask-${asking.asked}`, ask: asking, choices: permissionMenu(asking) };
  }

  async function choose(menu, choice) {
    if (view.sending) return;
    view.sending = { key: menu.key, id: choice };
    update();
    try {
      await reply(menu.ask.asked, { choice });
    } finally {
      view.sending = null;
      update();
    }
  }

  function lettered(event) {
    if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return false;
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    const card = current();
    if (key === "j" || key === "k") return hopTask(key === "j" ? 1 : -1), true;
    if (key === "r" && !view.rewind && pane.stage("review")) return true;
    if (key === "Enter" && enter(card)) return true;
    const menu = activeMenu(card);
    if (menu && !pendingDialog(card)) {
      const choice = menu.choices.find((each) => each.key.toLowerCase() === key);
      if (choice && state.may.approve) return choose(menu, choice.id), true;
      return false;
    }
    if (!card || !planShown(card)) return false;
    const wanted = verdictKey(key, { approve: state.may.approve, drive: state.may.drive, keeping: view.keeping || Boolean(view.comments?.length) });
    if (wanted === "accept") choosePlan("accept");
    if (wanted === "keep") keepPlanning();
    return Boolean(wanted);
  }

  function enter(card) {
    if (!card || document.activeElement?.closest?.("button, a, [role='tab']")) return false;
    if (card.state === "failed" && state.may.drive && !view.halted && !pendingAsk(card)) return again(), true;
    const begin = !card.items.length && startOf(card);
    if (begin && !begin.disabled) return begin.run(), true;
    return false;
  }

  function onKey(event) {
    if (steersItself(event.key, event.target)) return;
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
    if (asking?.ask === "question" && event.key === "Escape" && !event.target.closest?.(".composer")) {
      event.preventDefault();
      return reply(asking.asked, { dismiss: true });
    }
    const card = current();
    const menu = activeMenu(card);
    if (event.key !== "Escape" || event.defaultPrevented || event.target.closest?.(".composer")) return;
    if (menu && !typing(event.target) && state.may.approve) return (event.preventDefault(), choose(menu, "no"));
    if (menu) return;
    if (card && planShown(card) && !view.keeping && !typing(event.target) && state.may.approve) return draft() && changedPlan(draft()) ? undefined : choosePlan("dismiss");
    if (card?.state === "running") attempt(() => api("POST", `/api/cards/${id}/stop`));
  }

  function questionOf(item) {
    const kept = (view.questions ||= {});
    const held = (kept[item.asked] ||= { picked: [], others: [] });
    const submit = () => reply(item.asked, { answers: answersOf(item, held.picked, held.others) });
    return questionCard(
      item,
      held.picked,
      held.others,
      (index, label, single) => {
        const chosen = (held.picked[index] ||= new Set());
        if (single) return reply(item.asked, { answers: [[label]] });
        if (!item.questions[index].multi) chosen.clear();
        chosen.has(label) ? chosen.delete(label) : chosen.add(label);
        paintStream(current());
      },
      state.may.drive ? (index, text) => (held.others[index] = text) : null,
      submit,
    );
  }

  function waiting(card) {
    const dialog = pendingDialog(card);
    if (dialog) return { key: `dialog-${dialog.asked}`, body: dialogCard(dialog, (body) => answerDialog(dialog, body)) };
    const asking = pendingAsk(card);
    if (asking?.ask === "question") return { key: `ask-${asking.asked}`, body: questionOf(asking) };
    const menu = activeMenu(card);
    if (!menu) return null;
    const busy = view.sending?.key === menu.key ? view.sending.id : "";
    const send = (choice) => choose(menu, choice);
    return { key: menu.key, body: permissionInline(asking, ctx.root, { busy, choose: send, offer: offerFor(asking, card, { busy, choose: send }) }) };
  }

  function nodeOf(itemId) {
    if (itemId === BRIEF) return inner.querySelector(`[data-item="${BRIEF}"]`);
    const card = current();
    const from = card.items.findIndex((item) => item.id === itemId);
    if (from < 0) return null;
    const drawn = nodesByItem(inner);
    return card.items.slice(from).map((item) => drawn.get(item.id)).find(Boolean) || null;
  }

  function scrollTo(node, behavior) {
    const top = scroller.scrollTop + node.getBoundingClientRect().top - scroller.getBoundingClientRect().top - 16;
    follow.set(false);
    lock = Date.now() + LOCK;
    scroller.scrollTo({ top: Math.max(0, top), behavior: still.matches ? "auto" : behavior });
  }

  function uncover() {
    const found = receiptOf(current());
    if (!found || view.expanded.has(found.key)) return;
    view.expanded.add(found.key);
    follow.set(false);
    paintStream(current());
  }

  function reached(itemId) {
    uncover();
    const node = nodeOf(itemId);
    const run = node?.dataset.run;
    if (!run || view.expanded.has(run)) return node;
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
    view.stage = stagesOf(current()).findIndex((stage) => stage.id === stageId);
    view.picked = null;
    pane.stages();
    const moment = momentOf(current(), stageId);
    const node = moment && reached(moment);
    if (node) light(node);
    else toEnd();
  }

  function anchorNode(card, stageId) {
    const itemId = anchorsOf(card)[stageId];
    return itemId ? nodeOf(itemId) : null;
  }

  function spy() {
    const card = current();
    if (!card || Date.now() < lock || view.rewind) return;
    const reach = reachOf(card);
    const ids = stagesOf(card).map((stage) => stage.id);
    const edge = scroller.getBoundingClientRect().top + 48;
    let found = receiptOf(card) ? reach : 0;
    ids.slice(0, reach + 1).forEach((stageId, index) => {
      const node = anchorNode(card, stageId);
      if (node && node.getBoundingClientRect().top <= edge) found = index;
    });
    if (scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 8) found = reach;
    if (found === view.stage) return;
    view.stage = found;
    pane.stages();
  }

  function hopTask(by) {
    const { prev, next } = neighbours(state, id);
    const target = by < 0 ? prev : next;
    if (target) pane.show(target.id);
  }

  function toEnd() {
    follow.set(true);
    lock = Date.now() + LOCK;
    scroller.scrollTo({ top: scroller.scrollHeight, behavior: still.matches ? "auto" : "smooth" });
  }

  function paintNext(card) {
    const steps = {
      answer: { label: t("Answer|verb"), run: toEnd },
      retry: { label: t("Retry"), run: again },
      start: { label: t("Plan|verb"), run: start },
      review: { label: t("Review"), run: () => pane.stage("review") },
    };
    const waits = Boolean(pendingAsk(card) || pendingDialog(card) || planShown(card));
    pane.next?.(steps[taskStep(card, { may: state.may, waiting: waits, halted: view.halted, reviewable: changed(card, view) })]);
  }

  async function loadDiff(force = false) {
    if (!current()?.worktree) return;
    if (!(await fetchDiff(id, force))) return;
    paintChanges(current());
    settled = true;
    pane.stages();
  }

  function paintChanges(card) {
    const foot = card ? slot("summary", { card }) : null;
    const shown = asideOf(card, view, Boolean(foot));
    if (card?.worktree && view.diff === null && !view.diffError && !view.diffAt) loadDiff(true);
    if (shown) changes.update({ diff: view.diff, error: view.diffError, reviewable: changed(card, view), foot, bare: shown === "facts" });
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

  function reviewFile(path) {
    if (!parse(view.diff || "").some((file) => file.path === path)) return toast(t("No changes left in this file"));
    view.reviewing = path;
    if (pane.stage("review")) return;
    delete view.reviewing;
    openFile(path);
  }

  function holding() {
    const focused = document.activeElement;
    if (focused?.closest?.(".verdict, .cmt-pop, .bf-doc")) return true;
    if (inner.contains(focused) && focused.closest(".pe")) return Boolean(draft()) && current().planState === "pending";
    const selection = window.getSelection();
    return Boolean(selection && !selection.isCollapsed && inner.contains(selection.anchorNode));
  }

  function judged(card, nodes) {
    if (!planShown(card) || !(state.may.approve || state.may.drive)) return;
    const plan = lastPlan(card);
    const node = nodes.find((each) => each.dataset.item === `${plan?.id}:0`);
    const holder = judgeable(node, view, state.may, release);
    holder?.after(verdictOf(view, state.may, { draft: draft(), onAccept: () => choosePlan("accept"), onKeep: (text) => choosePlan("keep", text), onOpen: keepPlanning, onClose: () => ((view.keeping = false), release()), repaint: release }));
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
    const plan = planShown(card) ? lastPlan(card) : null;
    if (!follow.on() || !plan || plan.id === begun || !scroller.offsetParent) return;
    begun = plan.id;
    const node = nodeOf(plan.id);
    if (!node || node.offsetHeight <= scroller.clientHeight - 200) return;
    scrollTo(node, "auto");
    const at = scroller.scrollTop;
    document.fonts?.ready.then(() => scroller.scrollTop === at && nodeOf(plan.id) && scrollTo(nodeOf(plan.id), "auto"));
  }

  function paintStream(card, turning = false) {
    if (holding()) return;
    const rewinding = view.rewind ? [rewindCard()] : null;
    const found = rewinding ? null : receiptOf(card);
    if (!rewinding) receive(found);
    const drawn = rewinding || timeline(card, ctx);
    const nodes = found ? withReceipt(card, found, drawn) : drawn;
    if (!rewinding) judged(card, nodes);
    const focusedField = document.activeElement?.closest?.(".tl-ask") ? document.activeElement.selectionStart : null;
    const paint = () => keepFocus(inner, () => replace(inner, nodes));
    follow.still() && !rewinding ? keepPlace(scroller, inner, paint) : paint();
    if (focusedField !== null) {
      const input = inner.querySelector(".tl-ask input");
      input?.focus();
      input?.setSelectionRange(focusedField, focusedField);
    }
    if (!turning) follow.settle();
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
      return state.may.drive ? again : null;
    },
    halt: () => halt(),
    get halted() {
      return Boolean(view.halted);
    },
    get rewindTo() {
      const card = current();
      return state.may.drive && card?.worktree && card.state !== "running" ? rewindTo : null;
    },
    get root() {
      return current()?.worktree || current()?.repo || "";
    },
    expanded: view.expanded,
    people: () => state.people,
    toggle: (itemId) => {
      view.expanded.has(itemId) ? view.expanded.delete(itemId) : view.expanded.add(itemId);
      follow.turn(() => paintStream(current(), true), () => growth(inner));
    },
    openPlan: () => {
      const plan = lastPlan(current());
      if (plan) pick(plan.id);
    },
    openFile,
    reviewFile,
    near: () => nearby(scroller, inner, ".tl-edit"),
    review: () => pane.stage("review"),
  };

  let lastItems = -1;
  let lastState = "";
  function update() {
    const card = current();
    if (!card) return;
    const reach = reachOf(card);
    if (view.stage < 0 || (view.stage === view.reach && reach !== view.reach)) view.stage = reach;
    view.reach = reach;
    const changed = card.items.length !== lastItems || card.state !== lastState;
    if (changed && card.worktree && (card.state === "running" || lastState === "running")) loadDiff(lastState === "running" && card.state !== "running");
    if (card.state !== lastState && card.state !== "failed") view.halted = false;
    lastItems = card.items.length;
    lastState = card.state;
    paintStream(card);
    paintNext(card);
    paintChanges(card);
  }

  function hide() {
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
    },
    hide,
    destroy: () => {
      hide();
      grow.disconnect();
      changes.destroy();
    },
  };
}
