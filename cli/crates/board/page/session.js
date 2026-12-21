import { h, icon, replace, relative } from "./dom.js";
import { api, attempt, card as cardOf, open, state, toast } from "./app.js";
import { createComposer, filesOf } from "./composer.js";
import { timeline } from "./timeline.js";
import { createChanges } from "./changes.js";
import { docOf, linesOf, loadDiff as fetchDiff } from "./diffs.js";
import { allowedSaid, answersOf, pendingAsk, permissionInline, permissionMenu, questionCard } from "./asking.js";
import { closeDialog, dialogCard, pendingDialog, pickByKey } from "./dialogs.js";
import { folding, restore, sash } from "./sash.js";
import { brand } from "./brand.js";
import { pullTitle } from "./cardview.js";
import { steersItself, typing } from "./rail.js";
import { BRIEF, anchorsOf, changed, liveState, neighbours, reachOf, stagesOf } from "./stages.js";
import { stageHop, stagesPane, taskHop } from "./stepper.js";
import { retry } from "./inboxitem.js";
import { judgeable, verdictKey, verdictOf } from "./verdict.js";
import { many, t } from "./words.js";
import { slot } from "./slots.js";

const hasRepos = (card) => (card.trees ? card.trees.length > 0 : Boolean(card.repo));

const still = window.matchMedia("(prefers-reduced-motion: reduce)");
const LOCK = 700;

function lastPlan(card) {
  for (let index = card.items.length - 1; index >= 0; index -= 1) if (card.items[index].kind === "plan") return card.items[index];
  return null;
}

export function mountSession(root, id, tools, pane) {
  const view = docOf(id);
  restore("stages-w");
  const nav = h("nav.task-stages", { "aria-label": t("Stages") });
  const scroller = h("div.timeline");
  const inner = h("div.timeline-inner");
  scroller.append(inner);
  const composerWrap = h("div.composer-wrap");
  const centre = h("section.task-centre", {}, scroller, composerWrap);
  const stagesFold = folding("stages", () => nav);
  const stagesSash = sash({
    name: "stages-w",
    label: t("Resize the stages"),
    measure: () => nav.getBoundingClientRect().width,
    bounds: () => ({ min: 200, max: 420 }),
    shut: stagesFold.shut,
    onShut: stagesFold.onShut,
  });
  const changesFold = folding("changes", () => changes.element);
  const changes = createChanges({ refresh: () => loadDiff(true), review: () => pane.stage("review"), sized: true, shut: changesFold.shut, onShut: changesFold.onShut, lines: linesOf(id), active: () => pane.active() });
  stagesFold.paint();
  changesFold.paint();
  root.append(nav, stagesSash, centre, changes.sash, changes.element);
  tools.classList.add("task-bar");
  stagesSash.dataset.show = t("Show stages");
  changes.sash.dataset.show = t("Show changes");
  pane.sides([
    { edge: "start", element: nav, fold: stagesFold, show: t("Show stages"), hide: t("Hide stages") },
    { edge: "end", element: changes.element, fold: changesFold, show: t("Show changes"), hide: t("Hide changes") },
  ]);

  const current = () => cardOf(id);
  let stick = true;
  let lock = 0;
  scroller.addEventListener("scroll", () => {
    stick = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 80;
    spy();
  });
  const grow = new ResizeObserver(() => stick && !view.rewind && (scroller.scrollTop = scroller.scrollHeight));
  grow.observe(inner);
  const fresh = () => current()?.worktree && pane.active() && loadDiff(true);
  window.addEventListener("focus", fresh);
  pane.menu?.(menuGroups);

  const composer = createComposer({
    placeholder: t("Ask {}", brand.title),
    mode: () => current()?.mode,
    effort: () => current()?.effort,
    model: () => current()?.model,
    running: () => current()?.state === "running",
    task: current,
    files: (query) => filesOf(id, query),
    onEffort: (effort) => ((current().effort = effort), attempt(() => api("PATCH", `/api/cards/${id}`, { effort }))),
    onModel: (model) => ((current().model = model), attempt(() => api("PATCH", `/api/cards/${id}`, { model }))),
    onStop: () => attempt(() => api("POST", `/api/cards/${id}/stop`)),
    images: true,
    onSend: ({ text, images, effort }) => {
      stick = true;
      const asking = pendingAsk(current());
      if (asking?.ask === "permission" && state.may.drive && text && !images?.length) return reply(asking.asked, { choice: "instead", text });
      attempt(() => api("POST", `/api/cards/${id}/message`, { text, images, effort }));
    },
    actions: () => actions(),
  });
  composerWrap.append(composer.element);

  function actions() {
    const card = current();
    if (!card) return [];
    const list = [];
    if (card.column === "backlog" && card.state !== "running") list.push({ name: t("Start planning"), description: t("Explore the code and plan"), icon: "play", run: start });
    if (card.state === "running") list.push({ name: t("Stop agent"), description: t("End the current run"), run: () => attempt(() => api("POST", `/api/cards/${id}/stop`)) });
    if (card.worktree && hasRepos(card) && !card.pull) list.push({ name: t("Open pull request"), description: t("Push the branch"), icon: "pull", run: deliver });
    if (card.pull) list.push({ name: t("View pull request"), description: t("#{} on GitHub", card.pull.number), icon: "external", run: () => window.open(card.pull.url, "_blank") });
    if (card.link) list.push({ name: t("Open issue"), description: card.key, icon: "external", run: () => window.open(card.link, "_blank") });
    if (card.worktree) list.push({ name: t("Copy terminal command"), description: t("Open this worktree in a terminal"), icon: "terminal", run: copyCommand });
    list.push({ name: t("Move to done"), description: t("Close the task"), run: done });
    list.push({ name: t("Delete task"), description: t("Remove the card and its worktree"), icon: "trash", run: remove });
    return list;
  }

  function menuGroups() {
    const card = current();
    if (!card) return [];
    const reach = [];
    if (card.link) reach.push({ label: t("Open issue"), note: card.key, icon: "external", run: () => window.open(card.link, "_blank") });
    if (card.pull) reach.push({ label: t("Pull request #{}", card.pull.number), note: pullTitle(card.pull), icon: card.pull.state === "MERGED" ? "merged" : "pull", run: () => window.open(card.pull.url, "_blank") });
    if (card.worktree) reach.push({ label: t("Copy terminal command"), note: t("Open this worktree in a terminal"), icon: "terminal", run: copyCommand });
    const act = [];
    if (state.may.drive && card.column === "backlog" && card.state !== "running" && card.project) act.push({ label: t("Start planning"), icon: "play", run: start });
    if (state.may.drive && card.worktree && hasRepos(card) && !card.pull && card.state !== "running") act.push({ label: t("Open pull request"), note: t("Push the branch"), icon: "pull", run: deliver });
    if (state.may.drive && card.column !== "done") act.push({ label: t("Move to done"), icon: "check", run: done });
    const end = state.may.drive ? [{ label: t("Delete task"), icon: "trash", run: remove }] : [];
    return [{ items: reach }, { items: act }, { items: end }].filter((group) => group.items.length);
  }

  function copyCommand() {
    const card = current();
    navigator.clipboard?.writeText(`cd '${card.worktree}' && ${brand.name}`).then(() => toast(t("Command copied")));
  }

  async function start() {
    await attempt(() => api("POST", `/api/cards/${id}/start`));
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

  async function done() {
    await attempt(() => api("POST", `/api/cards/${id}/move`, { column: "done" }));
  }

  async function deliver() {
    const delivered = await attempt(() => api("POST", `/api/cards/${id}/deliver`));
    if (delivered?.pull) toast(t("Pull request #{} opened", delivered.pull.number));
  }

  async function remove() {
    const card = current();
    if (!window.confirm(t("Delete “{}”? Unpushed work is lost.", card.title))) return;
    const removed = await attempt(() => api("DELETE", `/api/cards/${id}`));
    if (removed) open({ name: "board" });
  }

  function adopt(changed) {
    const card = current();
    if (card && changed?.id === card.id) Object.assign(card, changed);
  }

  async function choosePlan(choice, text = "") {
    const card = current();
    if (!card || card.planState !== "pending" || view.judging) return;
    const comments = view.comments || [];
    view.judging = true;
    try {
      if (choice === "keep") {
        if (!text && !comments.length) return;
        await attempt(() => api("POST", `/api/cards/${id}/plan`, { choice: "keep", feedback: text, comments }));
      } else adopt(await attempt(() => api("POST", `/api/cards/${id}/plan`, { choice })));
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
    if (key === "ArrowLeft" || key === "ArrowRight") {
      stepStage(key === "ArrowLeft" ? -1 : 1);
      return true;
    }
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
    if (!pane.active() || steersItself(event.key, event.target)) return;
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
    if (card && planShown(card) && !view.keeping && !typing(event.target) && state.may.approve) return choosePlan("dismiss");
    if (card?.state === "running") attempt(() => api("POST", `/api/cards/${id}/stop`));
  }
  document.addEventListener("keydown", onKey);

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
    const hint = asking.input?.description || asking.reason || "";
    return { key: menu.key, hint, body: permissionInline(asking, ctx.root, { busy, choose: (choice) => choose(menu, choice) }) };
  }

  function nodeOf(itemId) {
    if (itemId === BRIEF) return inner.querySelector(`[data-item="${BRIEF}"]`);
    const card = current();
    const from = card.items.findIndex((item) => item.id === itemId);
    if (from < 0) return null;
    const drawn = new Map([...inner.querySelectorAll("[data-item]")].map((node) => [node.dataset.item, node]));
    for (const item of card.items.slice(from)) if (drawn.has(`${item.id}:0`)) return drawn.get(`${item.id}:0`);
    return null;
  }

  function scrollTo(node, behavior) {
    const top = scroller.scrollTop + node.getBoundingClientRect().top - scroller.getBoundingClientRect().top - 16;
    stick = false;
    lock = Date.now() + LOCK;
    scroller.scrollTo({ top: Math.max(0, top), behavior: still.matches ? "auto" : behavior });
  }

  function pick(itemId) {
    view.picked = itemId;
    const node = nodeOf(itemId);
    paintNav(current());
    if (!node) return;
    scrollTo(node, "smooth");
    node.classList.remove("lit");
    void node.offsetWidth;
    node.classList.add("lit");
  }

  function stepStage(by) {
    const card = current();
    const next = view.stage + by;
    if (!card || next < 0 || next > reachOf(card)) return;
    const stage = stagesOf(card)[next];
    if (by && pane.stage(stage.id)) return;
    view.stage = next;
    view.open[stage.id] = true;
    paintFrame(card);
    const node = anchorNode(card, stage.id);
    if (node) return scrollTo(node, "smooth");
    if (next === reachOf(card)) {
      lock = Date.now() + LOCK;
      scroller.scrollTo({ top: scroller.scrollHeight, behavior: still.matches ? "auto" : "smooth" });
    } else if (next === 0) scroller.scrollTo({ top: 0, behavior: still.matches ? "auto" : "smooth" });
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
    let found = 0;
    ids.slice(0, reach + 1).forEach((stageId, index) => {
      const node = anchorNode(card, stageId);
      if (node && node.getBoundingClientRect().top <= edge) found = index;
    });
    if (scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 8) found = reach;
    if (found === view.stage) return;
    view.stage = found;
    paintFrame(card);
  }

  function hopTask(by) {
    const { prev, next } = neighbours(state.cards, id);
    const target = by < 0 ? prev : next;
    if (target) pane.show(target.id);
  }

  function paintNav(card) {
    replace(
      nav,
      stagesPane(stagesOf(card), {
        open: view.open,
        view: stagesOf(card)[view.stage]?.id,
        picked: view.picked,
        onOpen: (stageId, shown) => ((view.open[stageId] = shown), paintNav(current())),
        onPick: pick,
      }),
    );
  }

  function paintBar(card) {
    const stages = stagesOf(card);
    const reach = reachOf(card);
    const tone = view.stage === reach ? liveState(card) : "";
    replace(pane.stepper, stageHop({ stages, at: view.stage, reach, tone, onStep: stepStage }));
    replace(tools, taskHop({ ...neighbours(state.cards, id), onHop: hopTask }));
  }

  function paintFrame(card) {
    paintBar(card);
    paintNav(card);
  }

  async function loadDiff(force = false) {
    if (!current()?.worktree) return;
    if (await fetchDiff(id, force)) paintChanges(current());
  }

  function paintChanges(card) {
    const shown = Boolean(card?.worktree);
    changes.element.hidden = !shown;
    changes.sash.hidden = !shown;
    if (!shown) return;
    if (view.diff === null && !view.diffError && !view.diffAt) loadDiff(true);
    changes.update({ diff: view.diff, error: view.diffError, reviewable: changed(card, view), foot: slot("summary", { card }) });
  }

  function openFile(path) {
    pane.reveal("end");
    changes.show(relative(String(path || ""), ctx.root));
  }

  function holding() {
    if (document.activeElement?.closest?.(".verdict, .cmt-pop")) return true;
    const selection = window.getSelection();
    return Boolean(selection && !selection.isCollapsed && inner.contains(selection.anchorNode));
  }

  function judged(card, nodes) {
    if (!planShown(card) || !(state.may.approve || state.may.drive)) return;
    const plan = lastPlan(card);
    const node = nodes.find((each) => each.dataset.item === `${plan?.id}:0`);
    const holder = judgeable(node, view, state.may, release);
    holder?.after(verdictOf(view, state.may, { onAccept: () => choosePlan("accept"), onKeep: (text) => choosePlan("keep", text), onOpen: keepPlanning, onClose: () => ((view.keeping = false), release()), repaint: release }));
  }

  function paintStream(card) {
    if (holding()) return;
    const rewinding = view.rewind ? [rewindCard()] : null;
    const nodes = rewinding || timeline(card, ctx);
    if (!rewinding) judged(card, nodes);
    const focusedField = document.activeElement?.closest?.(".tl-ask") ? document.activeElement.selectionStart : null;
    replace(inner, nodes);
    composerWrap.hidden = !pane.speaks();
    composerWrap.classList.toggle("dimmed", Boolean(rewinding));
    if (focusedField !== null) {
      const input = inner.querySelector(".tl-ask input");
      input?.focus();
      input?.setSelectionRange(focusedField, focusedField);
    }
    if (stick) scroller.scrollTop = scroller.scrollHeight;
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
    stick = true;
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
      stick = false;
      paintStream(current());
    },
    openPlan: () => {
      const plan = lastPlan(current());
      if (plan) pick(plan.id);
    },
    openFile,
    focus: () => composer.focus(),
  };

  function land(card) {
    const wanted = view.landing;
    if (wanted === undefined) return;
    delete view.landing;
    if (wanted < 0 || wanted >= reachOf(card)) return;
    view.stage = wanted;
    stepStage(0);
  }

  let lastItems = -1;
  let lastState = "";
  function update() {
    const card = current();
    if (!card) return;
    const reach = reachOf(card);
    if (view.stage < 0 || view.stage > reach || (view.stage === view.reach && reach !== view.reach)) view.stage = reach;
    view.reach = reach;
    const changed = card.items.length !== lastItems || card.state !== lastState;
    if (changed && card.worktree && (card.state === "running" || lastState === "running")) loadDiff(lastState === "running" && card.state !== "running");
    if (card.state !== lastState && card.state !== "failed") view.halted = false;
    lastItems = card.items.length;
    lastState = card.state;
    paintFrame(card);
    paintStream(card);
    land(card);
    paintChanges(card);
    composer.setMode(card.mode);
    composer.refresh();
  }

  return {
    update,
    keep: composer.keep,
    take: composer.take,
    destroy: () => {
      document.removeEventListener("keydown", onKey);
      window.removeEventListener("focus", fresh);
      grow.disconnect();
      changes.destroy();
    },
  };
}
