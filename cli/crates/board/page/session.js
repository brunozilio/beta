import { h, icon, replace, ago, relative } from "./dom.js";
import { api, attempt, card as cardOf, open, projectName, repoName, state, toast } from "./app.js";
import { createComposer, filesOf } from "./composer.js";
import { timeline } from "./timeline.js";
import { diffView } from "./diff.js";
import { answersOf, pendingAsk, permissionCard, permissionMenu, questionCard } from "./asking.js";
import { closeDialog, dialogCard, pendingDialog, pickByKey } from "./dialogs.js";
import { restore, sash } from "./sash.js";
import { brand, LOGO } from "./brand.js";
import { pullTitle } from "./cardview.js";
import { typing } from "./rail.js";
import { anchorsOf, liveState, neighbours, reachOf, stagesOf } from "./stages.js";
import { moreButton, stageHop, stagesPane, taskHop } from "./stepper.js";
import { judgeable, verdictKey, verdictOf } from "./verdict.js";
import { many, t } from "./words.js";

const hasRepos = (card) => (card.trees ? card.trees.length > 0 : Boolean(card.repo));

const still = window.matchMedia("(prefers-reduced-motion: reduce)");
const LOCK = 700;

function rise(element) {
  if (still.matches) return;
  element.animate([{ opacity: 0, transform: "translateY(8px)" }, { opacity: 1, transform: "none" }], { duration: 200, easing: "cubic-bezier(0.2, 0, 0, 1)" });
}

function lastPlan(card) {
  for (let index = card.items.length - 1; index >= 0; index -= 1) if (card.items[index].kind === "plan") return card.items[index];
  return null;
}

export function mountSession(root, id, tools) {
  const view = state.docs[id] || (state.docs[id] = { expanded: new Set(), folded: new Set(), diff: null, diffAt: 0, hot: 0, feedback: "", open: {}, stage: -1, reach: -1, picked: null });
  restore("changes-w");
  const nav = h("nav.task-stages", { "aria-label": t("Stages") });
  const scroller = h("div.timeline");
  const inner = h("div.timeline-inner");
  scroller.append(inner);
  const dock = h("div.ask-dock");
  const composerWrap = h("div.composer-wrap");
  const centre = h("section.task-centre", {}, scroller, dock, composerWrap);
  const changesHead = h("header.changes-head");
  const changesBody = h("div.changes-body");
  const changes = h("aside.task-changes", { "aria-label": t("Changes") }, changesHead, changesBody);
  const changesSash = sash({
    name: "changes-w",
    label: t("Resize the changes panel"),
    invert: true,
    measure: () => changes.getBoundingClientRect().width,
    bounds: () => ({ min: 280, max: Math.max(280, root.getBoundingClientRect().width - 620) }),
  });
  root.append(nav, centre, changesSash, changes);
  tools?.classList.add("task-bar");

  const current = () => cardOf(id);
  let stick = true;
  let lock = 0;
  scroller.addEventListener("scroll", () => {
    stick = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 80;
    spy();
  });

  const composer = createComposer({
    placeholder: t("Ask {}", brand.title),
    mode: () => current()?.mode,
    effort: () => current()?.effort,
    model: () => current()?.model,
    running: () => current()?.state === "running",
    files: (query) => filesOf(id, query),
    onEffort: (effort) => ((current().effort = effort), attempt(() => api("PATCH", `/api/cards/${id}`, { effort }))),
    onModel: (model) => ((current().model = model), attempt(() => api("PATCH", `/api/cards/${id}`, { model }))),
    onStop: () => attempt(() => api("POST", `/api/cards/${id}/stop`)),
    images: true,
    onSend: ({ text, images, effort }) => {
      stick = true;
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
    adopt(await attempt(() => api("POST", `/api/cards/${id}/answer`, { asked, ...body })));
  }

  function activeMenu(card) {
    const asking = card ? pendingAsk(card) : null;
    if (asking?.ask !== "permission") return null;
    return {
      key: `ask-${asking.asked}`,
      choices: permissionMenu(asking),
      choose: (choice) => reply(asking.asked, { choice }),
      submit: state.may.drive ? (text) => text && reply(asking.asked, { choice: "instead", text }) : null,
    };
  }

  function lettered(event) {
    if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return false;
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    const card = current();
    if (key === "ArrowLeft" || key === "ArrowRight") {
      if (event.target.closest?.('[role="separator"]')) return false;
      stepStage(key === "ArrowLeft" ? -1 : 1);
      return true;
    }
    if (key === "j" || key === "k") return hopTask(key === "j" ? 1 : -1), true;
    const menu = activeMenu(card);
    if (menu && !pendingDialog(card)) {
      const choice = menu.choices.find((each) => each.key.toLowerCase() === key);
      if (choice) return (view.pick ? view.pick(choice.id) : menu.choose(choice.id)), true;
      return false;
    }
    if (!card || !planShown(card)) return false;
    const wanted = verdictKey(key, { approve: state.may.approve, drive: state.may.drive, keeping: view.keeping || Boolean(view.comments?.length) });
    if (wanted === "accept") choosePlan("accept");
    if (wanted === "keep") keepPlanning();
    return Boolean(wanted);
  }

  function onKey(event) {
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
    if (!menu) {
      if (event.key !== "Escape" || event.defaultPrevented || event.target.closest?.(".composer")) return;
      if (card && planShown(card) && !view.keeping && !typing(event.target) && state.may.approve) return choosePlan("dismiss");
      if (card?.state === "running") attempt(() => api("POST", `/api/cards/${id}/stop`));
      return;
    }
    const writing = event.target.closest?.("textarea, input");
    if (writing && !event.target.closest(".ask")) return;
    const count = menu.choices.length + (menu.submit ? 1 : 0);
    if (event.key === "Escape") return (event.preventDefault(), menu.choose("no"));
    if ((event.key === "ArrowDown" || event.key === "ArrowUp") && !writing) {
      event.preventDefault();
      view.hot = (view.hot + (event.key === "ArrowDown" ? 1 : count - 1)) % count;
      update();
      if (menu.submit && view.hot === count - 1) document.querySelector(".ask input")?.focus();
    }
    if (event.key === "Enter" && !writing && view.hot < menu.choices.length) menu.choose(menu.choices[view.hot].id);
  }
  document.addEventListener("keydown", onKey);

  function choicesOf(menu) {
    if (view.menuKey !== menu.key) {
      view.menuKey = menu.key;
      view.hot = 0;
      view.feedback = "";
    }
    const last = menu.choices.length;
    const field = h("input", {
      value: view.feedback,
      placeholder: t("Do something else"),
      "aria-label": t("Tell the agent what to do instead"),
      onfocus: () => {
        if (view.hot !== last) {
          view.hot = last;
          paintChoices();
        }
      },
      oninput: (event) => (view.feedback = event.target.value),
      onkeydown: (event) => {
        if (event.key === "Enter") menu.submit(view.feedback.trim());
        if (event.key === "ArrowUp") {
          view.hot = last - 1;
          event.target.blur();
          update();
        }
      },
    });
    const choices = h("div.choices", { role: "listbox" });
    const sending = () => view.sending?.key === menu.key;
    async function pick(choiceId) {
      if (sending()) return;
      view.sending = { key: menu.key, id: choiceId };
      paintChoices();
      try {
        await menu.choose(choiceId);
      } finally {
        view.sending = null;
        update();
      }
    }
    view.pick = pick;
    function hover(index) {
      if (view.hot === index || sending() || document.activeElement === field) return;
      view.hot = index;
      choices.querySelectorAll(".choice").forEach((row, at) => {
        row.classList.toggle("on", at === index);
        row.setAttribute("aria-selected", String(at === index));
      });
    }
    function paintChoices() {
      choices.classList.toggle("sending", sending());
      replace(
        choices,
        menu.choices.map((choice, index) => {
          const sent = sending() && view.sending.id === choice.id;
          return h(
            `button.choice${view.hot === index ? ".on" : ""}${sent ? ".sent" : ""}`,
            { role: "option", "aria-selected": String(view.hot === index), "aria-busy": String(sent), onmouseenter: () => hover(index), onclick: () => pick(choice.id) },
            h("span.num", {}, choice.key),
            choice.label,
            sent ? h("span.hint.spin", { "aria-hidden": "true" }) : null,
          );
        }),
        menu.submit ? h(`label.choice.field${view.hot === last ? ".on" : ""}`, { onmouseenter: () => hover(last) }, field) : null,
      );
    }
    paintChoices();
    return choices;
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

  function bottom(card) {
    const dialog = pendingDialog(card);
    if (dialog) return dialogCard(dialog, (body) => answerDialog(dialog, body));
    const asking = pendingAsk(card);
    if (asking?.ask === "question") return questionOf(asking);
    const menu = activeMenu(card);
    return menu ? permissionCard(asking, ctx.root, choicesOf(menu)) : null;
  }

  function nodeOf(itemId) {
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
    if (target) open({ name: "card", id: target.id });
  }

  function paintNav(card) {
    replace(
      nav,
      stagesPane(card, stagesOf(card), {
        open: view.open,
        view: stagesOf(card)[view.stage]?.id,
        picked: view.picked,
        onOpen: (stageId, shown) => ((view.open[stageId] = shown), paintNav(current())),
        onPick: pick,
      }),
    );
  }

  function paintBar(card) {
    if (!tools) return;
    const stages = stagesOf(card);
    const reach = reachOf(card);
    const tone = view.stage === reach ? liveState(card) : "";
    replace(tools, stageHop({ stages, at: view.stage, reach, tone, onStep: stepStage }), h("span.grow"), taskHop({ ...neighbours(state.cards, id), onHop: hopTask }), moreButton(menuGroups));
  }

  function paintFrame(card) {
    paintBar(card);
    paintNav(card);
  }

  async function loadDiff(force = false) {
    if (!current()?.worktree) return;
    if (!force && Date.now() - view.diffAt < 2500) return;
    view.diffAt = Date.now();
    const found = await api("GET", `/api/cards/${id}/diff`).catch(() => null);
    if (!found) return;
    view.diff = found.diff;
    paintChanges(current(), true);
  }

  let drawnDiff = null;
  function paintChanges(card, force = false) {
    const shown = Boolean(card?.worktree);
    changes.hidden = !shown;
    changesSash.hidden = !shown;
    if (!shown) return;
    replace(
      changesHead,
      h("span.changes-title", {}, t("Changes")),
      card.added || card.removed ? h("span.diffstat.bare", {}, h("span.plus", {}, `+${card.added}`), h("span.minus", {}, `-${card.removed}`)) : null,
      h("span.grow"),
      h("button.icon-btn", { type: "button", "data-tip": t("Refresh changes"), "aria-label": t("Refresh changes"), onclick: () => loadDiff(true) }, icon("refresh")),
    );
    if (view.diff === null) {
      loadDiff(true);
      return replace(changesBody, h("div.blank-doc", {}, t("Loading…")));
    }
    if (!force && drawnDiff === view.diff) return;
    drawnDiff = view.diff;
    const top = changesBody.scrollTop;
    const drawn = diffView(view.diff, view.folded, (path) => {
      view.folded.has(path) ? view.folded.delete(path) : view.folded.add(path);
      paintChanges(current(), true);
    });
    replace(changesBody, drawn || h("div.blank-doc", {}, icon("diff"), t("No changes yet")));
    changesBody.scrollTop = top;
  }

  function openFile(path) {
    const shown = relative(String(path || ""), ctx.root);
    if (view.folded.delete(shown)) paintChanges(current(), true);
    const file = [...changesBody.querySelectorAll(".diff-file")].find((node) => node.id === `file-${shown}`);
    file?.scrollIntoView({ block: "start", behavior: still.matches ? "auto" : "smooth" });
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
    const nodes = rewinding || (card.items.length || card.state === "running" ? timeline(card, ctx) : []);
    if (!rewinding) judged(card, nodes);
    const asking = nodes.length && !rewinding ? bottom(card) : null;
    const focusedField = document.activeElement?.closest?.(".ask") ? document.activeElement.selectionStart : null;
    replace(inner, nodes.length ? nodes : empty(card));
    replace(dock, asking || []);
    const docked = asking ? (asking.classList.contains("question") ? "question" : view.menuKey || "ask") : "";
    if (asking && docked !== view.docked) rise(asking);
    if (!asking && view.docked) rise(composerWrap);
    view.docked = docked;
    dock.hidden = !asking;
    composerWrap.hidden = Boolean(asking);
    composerWrap.classList.toggle("dimmed", Boolean(rewinding));
    if (asking && focusedField !== null) {
      const input = dock.querySelector(".ask input");
      input?.focus();
      input?.setSelectionRange(focusedField, focusedField);
    }
    if (stick) scroller.scrollTop = scroller.scrollHeight;
  }

  function empty(card) {
    const recent = state.cards.filter((each) => each.id !== card.id && each.items.length).slice(0, 3);
    return h(
      "div.empty-agent",
      {},
      h("div.wordmark", {}, h("img.brand-mark", { src: LOGO, alt: "" }), brand.title),
      card.column === "backlog" && state.may.drive
        ? h(
            "div.start-card",
            {},
            h("h2", {}, card.title),
            h(
              "div.row",
              {},
              projectName(card) ? h("span.ref-chip", {}, icon("repo"), projectName(card)) : null,
              h("button.btn.primary", { disabled: !card.project || card.state === "running", onclick: start }, icon("play"), t("Start planning")),
            ),
          )
        : null,
      recent.length
        ? h(
            "div.recent",
            {},
            h("h3", {}, t("Recent")),
            recent.map((each) => h("div.recent-row", { onclick: () => open({ name: "card", id: each.id }) }, h("span.r-name", {}, each.title), h("span.r-age", {}, ago(each.updatedAt)))),
          )
        : null,
    );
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
    get rewindTo() {
      const card = current();
      return state.may.drive && card?.worktree && card.state !== "running" ? rewindTo : null;
    },
    get root() {
      return current()?.worktree || current()?.repo || "";
    },
    expanded: view.expanded,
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
    repoName,
    projectName: () => projectName(current()),
  };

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
    lastItems = card.items.length;
    lastState = card.state;
    paintFrame(card);
    paintStream(card);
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
      tools?.classList.remove("task-bar");
    },
  };
}
