import { h, icon, replace } from "./dom.js";
import { api, attempt, card as cardOf, hopTask, mayOn, open, render, state, toast } from "./app.js";
import { docOf, linesOf, loadDiff, loadEarly } from "./diffs.js";
import { agentBusy, moving, stops } from "./stopping.js";
import { toggleMenu } from "./menu.js";
import { typing } from "./rail.js";
import { composerView, face, threadView } from "./thread.js";
import { createFiles } from "./reviewdiff.js";
import { anchorOf, bubblesView, openOn, openThreads, pending, totals } from "./reviewfiles.js";
import { adopted, partly } from "./tasksync.js";
import { many, t } from "./words.js";
import { awaitedView, changesView, flowsView, reviewed, tabsOf, tabsView, uncapturedView } from "./reviewmap.js";
import { shotsView } from "./reviewshots.js";
import { reviewStep } from "./nextstep.js";
import { createPullBlock } from "./pullblock.js";
import { FIXES, doubts, inReview, pullNext, unopened } from "./pulls.js";
import { askFix, closePulls, openPull, opening } from "./mergeway.js";
import { createStep, keepFocus, stepsOf } from "./reviewstep.js";
import { modelGroups, MODELS_WIDTH, SEARCHED } from "./modelmenu.js";
import { alone, modelRows } from "./models.js";
import { byModel, findingView, threadsOf } from "./findings.js";
import { findingActs } from "./findingacts.js";
import { againWith, keepAgain, keepReader, keptReader, offeredTo, opinionView, readerPick, waitingOf } from "./opinion.js";
import { splitUp } from "./reviewsteps.js";

function delta(added, removed) {
  return h("span.rv-delta", {}, h("span.d-add", {}, `+${added}`), h("span.d-del", {}, `−${removed}`));
}

export function mountReview(root, id, pane, tools) {
  const view = docOf(id);
  const { reading } = pane;
  let shown;
  let drawn = "";
  let live = false;
  let composing = null;
  let editing = null;
  let busy = "";
  let lastState = "";
  let lastRead = "";
  let talked = new Map();
  let tab = "code";
  let awaited = false;
  const drafts = new Map();
  const known = new Set();
  view.talking = () => {
    const replies = [...drafts].filter(([, text]) => text.trim());
    const now = { composing: composing?.text.trim() ? composing : null, editing: editing?.text.trim() ? editing : null, replies };
    return now.composing || now.editing || replies.length ? now : null;
  };
  let primed = false;
  let foreseen = false;
  const head = h("div.rv-head");
  const body = h("div.rv-body");
  const centre = h("section.rv-main", { tabindex: "-1", "aria-label": t("Changes") }, head, body);
  const side = h("aside.rv-side", { "aria-label": t("Notes") });
  const frame = h("div.rv", {}, centre, side);
  root.append(frame);
  pane.side({ edge: "end", element: side, show: t("Show notes"), hide: t("Hide notes") });

  const current = () => cardOf(id);
  const me = () => ({ id: state.me.id, name: state.me.name || state.person, photo: state.me.photo });
  const threads = () => current()?.threads || [];
  const talks = () => threadsOf(current());
  const can = () => Boolean(mayOn(current()).approve);
  const isViewed = reading.viewed;
  const cluster = reading.cluster;
  let finishing = "";

  async function finish(on) {
    const card = current();
    const print = view.print;
    if (!can() || !print || card?.gate?.print !== print || finishing === `${print}:${on}`) return;
    finishing = `${print}:${on}`;
    const done = await attempt(() => api("POST", `/api/cards/${id}/reviewed`, { print, on }));
    if (done) adopt(done);
  }

  function marked() {
    const { done, all } = reading.counted();
    const whole = all > 0 && done >= all;
    const held = unopened(current()) && (doubts(current()) > 0 || agentBusy(current()));
    if (whole && !held && inReview(current())) finish(true);
    if (!whole && current()?.gate?.done && current().gate.done === view.print) finish(false);
  }

  function fresh(kept) {
    const was = kept.fresh;
    kept.fresh = false;
    return was;
  }

  const talk = {
    me: () => state.me?.id,
    editor: (thread, comment) =>
      composerView({
        text: editing.text,
        saving: t("Save"),
        focusKey: `edit:${comment.id}`,
        focus: fresh(editing),
        onInput: (text) => (editing.text = text),
        onSave: (text) => change("PATCH", "comments", { thread: thread.id, comment: comment.id, text }, () => edit(null, thread.path)),
        onCancel: () => edit(null, thread.path),
      }),
  };

  function threadOf(thread) {
    if (thread.finding) return findingView(thread, { drafts, drive: Boolean(mayOn(current()).drive), busy: Boolean(busy), onFinding: answered });
    return threadView(thread, {
      me: talk.me(),
      can: can(),
      drafts,
      fresh: (comment) => !known.has(comment.id) && Boolean(known.add(comment.id)),
      editing: editing?.thread === thread.id ? editing.comment : null,
      editor: (comment) => talk.editor(thread, comment),
      onReply: (text) => change("POST", "comments", { thread: thread.id, text }, () => drafts.delete(thread.id)),
      onReact: (comment, kind) => change("POST", "reactions", { thread: thread.id, comment: comment.id, kind }),
      onResolve: (resolved) => change("POST", "resolve", { thread: thread.id, resolved }, () => resolved || focusReply(thread)),
      onEdit: (comment) => edit({ thread: thread.id, comment: comment.id, text: comment.text, fresh: true }, thread.path),
      onRemove: (comment) => change("DELETE", "comments", { thread: thread.id, comment: comment.id }),
    });
  }

  const listed = createFiles({
    lines: linesOf(id),
    threads: talks,
    can,
    thread: threadOf,
    composing: () => composing,
    composer: () =>
      composerView({
        text: composing.text,
        by: me(),
        line: composing.line,
        focus: fresh(composing),
        onInput: (text) => (composing.text = text),
        onSave: keep,
        onCancel: () => compose(null),
      }),
    compose: (file, line) => {
      const anchor = anchorOf(line);
      const found = openOn(talks(), file.path, anchor);
      if (!found) return compose({ path: file.path, ...anchor, text: "", fresh: true });
      focusReply(found);
    },
    viewed: isViewed,
    onCurrent: (path) => {
      reading.current = path;
      pane.stages();
    },
    stale: (path) => Boolean(cluster()?.stale.includes(path)),
    setViewed: (path, on) => {
      reading.mark([path], on);
      marked();
      pane.stages();
      paintHead();
      paintTop(current());
      paintSide(current());
    },
  });

  function focusReply(thread) {
    requestAnimationFrame(() => requestAnimationFrame(() => {
      const field = [...frame.querySelectorAll("[data-focus]")].find((each) => each.getAttribute("data-focus") === `reply:${thread.id}`);
      field?.focus({ preventScroll: true });
      field?.scrollIntoView({ block: "nearest" });
    }));
  }

  function showCluster(fresh) {
    const now = cluster();
    if (!tabsOf(now).some(([each]) => each === tab)) tab = "code";
    drawn = now.name;
    pane.stages();
    if (tab === "preview") replace(body, shotsView(id, now, view.map?.at));
    else if (tab === "flows") replace(body, flowsView(now));
    else if (reading.waiting) replace(body, awaitedView(now.files, isViewed));
    else {
      replace(body, listed.element);
      listed.update(now.files, fresh ? (now.files.find((file) => !isViewed(file.path)) || now.files[0]).path : "");
    }
    paintHead();
    paintTop(current());
    paintSide(current());
  }

  function pick(index) {
    if (!reading.clusters.length) return;
    reading.pick(index);
    tab = "code";
    if (composing) compose(null);
    showCluster(true);
    centre.scrollTop = 0;
  }

  function markCluster() {
    const now = cluster();
    if (!now) return;
    const paths = now.files.map((file) => file.path);
    const undo = reviewed(now, isViewed);
    reading.mark(paths, !undo);
    marked();
    if (undo) return showCluster(true);
    if (tab === "code") listed.shut(paths);
    const next = reading.clusters.findIndex((each) => !reviewed(each, isViewed));
    toast(t("Cluster reviewed"));
    if (next >= 0) pick(next);
    else showCluster(false);
  }

  function compose(next) {
    const before = composing?.path;
    composing = next;
    if (before && before !== next?.path) listed.repaint(before);
    if (next) listed.repaint(next.path);
  }

  function edit(next, path) {
    editing = next;
    listed.repaint(path);
  }

  async function change(method, action, payload, then = null) {
    const done = await attempt(() => api(method, `/api/cards/${id}/${action}`, payload));
    if (!done) return null;
    then?.();
    adopt(done);
    return done;
  }

  async function keep(text) {
    const { path, side, line } = composing;
    const done = await change("POST", "threads", { path, side, line, text });
    if (done && composing?.path === path && composing.line === line) compose(null);
  }

  function paintTalk() {
    const now = new Map();
    for (const thread of talks()) now.set(thread.path, `${now.get(thread.path) || ""}${JSON.stringify(thread)}`);
    const paths = new Set([...now.keys(), ...talked.keys()]);
    for (const path of paths) if (now.get(path) !== talked.get(path)) listed.repaint(path);
    talked = now;
  }

  async function load(force = true) {
    if (!(await loadDiff(id, force))) return;
    update();
    pane.stages();
  }

  async function foresee() {
    if (foreseen) return;
    foreseen = true;
    if (!(await loadEarly(id))) return;
    update();
    pane.stages();
  }

  function adopt(changed) {
    adopted(current(), changed);
    render();
  }

  async function send(requested) {
    const count = openThreads(threads()).filter(pending).length;
    if (!count || busy) return;
    busy = requested ? "request" : "send";
    paintSide(current());
    const done = await attempt(() => api("POST", `/api/cards/${id}/notes`, { requested }));
    busy = "";
    if (done) {
      toast(many("{} note sent to the agent", "{} notes sent to the agent", count));
      adopt(done);
    }
    paintSide(current());
  }

  async function act(name, work, told) {
    if (busy) return;
    busy = name;
    paintSide(current());
    const done = await attempt(work);
    busy = "";
    if (done) {
      const said = told(done);
      if (said) toast(said);
      adopt(done);
    }
    paintSide(current());
  }

  function approve(sure = false) {
    if (sure !== true && stops(current(), "done")) return toast(t("The agent is still working"), { action: { label: t("Stop and move"), run: () => approve(true) } });
    const wanted = moving(current(), "done");
    act("approve", () => api("POST", `/api/cards/${id}/move`, wanted), () => t("Moved to Done"));
  }
  function conclude() {
    const { print } = view;
    if (!print) return;
    const all = reading.files.map((file) => file.path);
    act("finish", () => opening(id, () => api("POST", `/api/cards/${id}/reviewed`, { print, on: true })), () => (reading.mark(all, true), pane.stages(), ""));
  }
  function chooseReader(anchor) {
    const card = current();
    const missed = card.opinion?.state === "failed";
    const readers = offeredTo(card, view);
    const rows = modelRows(readers, "", (missed && againWith(card, view)) || keptReader(readers));
    const pick = (model) => {
      keepReader(model);
      if (missed) keepAgain(current(), view, model);
      paintSide(current());
      pane.stages();
    };
    return toggleMenu({ anchor, label: t("Model for the second opinion"), side: "bottom-end", width: MODELS_WIDTH, search: rows.length > SEARCHED, placeholder: t("Search…"), groups: modelGroups(rows, pick) });
  }

  let shutReader = null;
  const readerButton = readerPick((anchor) => (shutReader = chooseReader(anchor)));

  const found = () => (mayOn(current()).drive ? waitingOf(current()?.opinion).length : 0);

  const settling = findingActs({ id, act, count: found });
  const fixAll = settling.all;

  async function answered(finding, name, text) {
    const key = `finding:${finding.id}`;
    await settling.run(finding, name, text);
    if (!talks().some((thread) => thread.id === key)) drafts.delete(key);
  }

  function goTo(path, nodeId, at = "") {
    const inside = reading.clusters.findIndex((each) => each.files.some((file) => file.path === path));
    if (inside >= 0 && (inside !== reading.picked || tab !== "code")) pick(inside);
    pane.settle();
    listed.reveal(path, nodeId, at);
  }

  const opined = (card) =>
    opinionView({
      card,
      opinion: card.opinion || null,
      print: view.print,
      readers: offeredTo(card, view),
      reader: keptReader(offeredTo(card, view)),
      again: card.opinion?.state === "failed" ? againWith(card, view) : "",
      drive: Boolean(mayOn(current()).drive),
      busy: Boolean(busy || view.asked),
      onAsk: (model) => act("opinion", () => pane.ask(model), () => ""),
      onStop: () => act("opinion", () => api("DELETE", `/api/cards/${id}/opinion`), () => ""),
      pick: readerButton,
    });

  const nextCluster = () => pick(reading.clusters.findIndex((each) => !reviewed(each, isViewed)));

  const step = createStep({
    onMark: markCluster,
    onNext: nextCluster,
    onView: () => {
      const held = step.element.contains(document.activeElement);
      listed.viewNext();
      if (held) step.focus();
    },
    onFinish: conclude,
    onFix: fixAll,
  });
  const pulled = createPullBlock({ id, read: () => reading.counted() });
  step.element.prepend(pulled.element);
  const talking = h("div.rv-talking", { tabindex: "-1" });
  const held = h("section.rv-verdict", { "aria-label": t("Next step") }, h("div.rv-main-step", {}, h("button.btn.rv-step-go.primary", { type: "button", disabled: true }, t("Mark reviewed"), h("kbd", { "aria-hidden": "true" }, "R"))));

  function quietActions(card, waiting) {
    if (!mayOn(current()).drive) return [];
    const { done, all } = reading.counted();
    const quiet = (look, name, label, run) => h(`button.btn.ghost${look}`, { type: "button", "data-focus": `step:${name}`, onclick: run }, label);
    return [
      card.column !== "done" && !unopened(card) && (done >= all || card.pull?.state === "MERGED") ? quiet("", "approve", t("Approve"), step.settled(approve)) : null,
      waiting ? quiet(".danger", "request", busy === "request" ? t("Sending…") : t("Request changes"), () => send(true)) : null,
      pulled.skip(),
    ];
  }

  function paintNext(card) {
    if (!card || !reading.files.length || busy) return pane.next(null);
    const notes = openThreads(threads()).filter(pending).length;
    const decide = () => pane.reveal("end");
    const shown = (run) => () => (decide(), run());
    const steps = {
      fix: { label: t("Fix all"), run: fixAll },
      mark: { label: t("Mark reviewed"), run: markCluster },
      next: { label: t("Next cluster"), run: nextCluster },
      view: { label: t("Mark as viewed"), run: () => listed.viewNext() },
      send: { label: many("Send {} note", "Send {} notes", notes), run: () => send(false) },
      finish: { label: t("Approve and open PR"), run: shown(conclude) },
      reopen: { label: t("Try again|verb"), run: shown(() => act("open", () => openPull(id), () => "")) },
      merge: { label: t("Merge"), run: decide },
      close: { label: t("Close pull request"), run: () => act("close", () => closePulls(id), () => "") },
      conflict: { label: FIXES.conflict(), run: () => act("fix", () => askFix(id, "conflict"), () => "") },
      checks: { label: FIXES.checks(), run: () => act("fix", () => askFix(id, "checks"), () => "") },
    };
    const own = reviewStep(stepsOf({ card, may: mayOn(current()), ...reading.counted() })[0] || { kind: "" }, Boolean(notes && mayOn(current()).drive), found());
    const after = mayOn(current()).drive ? pullNext(card, reading.counted()) : "";
    pane.next(steps[FIXES[after] || after === "reopen" || (after === "merge" && own !== "send") ? after : own || after]);
  }

  function paintSide(card) {
    paintNext(card);
    if (card && reading.waiting) {
      replace(talking, changesView(cluster()), uncapturedView(cluster()));
      return replace(side, talking, held);
    }
    if (!card || !reading.files.length) return replace(side);
    const waiting = openThreads(threads()).filter(pending);
    const open = openThreads(threads()).filter((thread) => pending(thread) || !byModel(thread.comments[0]));
    const sendLabel = many("Send {} note", "Send {} notes", waiting.length);
    if (step.element.parentNode !== side) replace(side, talking, step.element);
    keepFocus(talking, () =>
      replace(
        talking,
        opined(card),
        changesView(cluster()),
        uncapturedView(cluster()),
        open.length
          ? h(
              "section.rv-notes",
              {},
              h("h2.rv-label", {}, t("Notes")),
              bubblesView(open, { face: (by) => face(by, true), waiting: pending, onReveal: (thread) => goTo(thread.path, `rv-thread-${thread.id}`) }),
              waiting.length && mayOn(current()).drive ? h("button.btn.rv-send", { type: "button", "data-focus": "send", onclick: () => send(false) }, icon("arrowUp"), busy === "send" ? t("Sending…") : sendLabel) : null,
            )
          : null,
      ),
    );
    if (!talking.contains(readerButton)) shutReader?.(false);
    pulled.update();
    step.update({ card, may: mayOn(current()), busy, found: found(), quiet: pulled.acts(), ...reading.counted() }, quietActions(card, waiting.length));
  }

  function paintHead() {
    const now = cluster();
    if (!reading.files.length && !reading.waiting) return replace(head);
    if (now) {
      const sum = totals(now.files);
      const seenHere = now.files.filter((file) => isViewed(file.path)).length;
      return replace(
        head,
        h("h1.rv-title", {}, now.name),
        h("span.rv-meta", {}, many("{} file", "{} files", now.files.length), reading.waiting ? null : delta(sum.added, sum.removed)),
        tabsView({ cluster: now, tab, waiting: reading.waiting, seen: seenHere, onTab: (next) => ((tab = next), showCluster(false)) }),
      );
    }
    const sum = totals(reading.files);
    replace(
      head,
      h("h1.rv-title", {}, t("Changes")),
      h("span.rv-meta", {}, many("{} file", "{} files", reading.files.length), delta(sum.added, sum.removed)),
    );
  }

  function paintTop(card) {
    if (!live || !card) return;
    const sum = totals(reading.files);
    replace(tools, !reading.waiting && splitUp(reading) && !card.pull ? delta(sum.added, sum.removed) : null, reading.files.length ? progress() : null);
  }

  function progress() {
    const { done, all, clustered } = reading.counted();
    const tip = clustered ? t("{} of {} clusters reviewed", done, all) : t("{} of {} viewed", done, all);
    return h("span.rv-progress", { "data-tip": tip }, `${done}/${all}`, h("span.rv-bar", { "aria-hidden": "true" }, h("i", { style: { width: `${(done / all) * 100}%` } })));
  }

  function empty(text, action) {
    frame.classList.add("bare");
    frame.classList.remove("mapped");
    replace(head);
    replace(side);
    replace(body, h("div.rv-none", {}, h("div.rv-none-art", { "aria-hidden": "true" }, h("span"), h("span", {}, h("i"), h("i"), h("i"))), h("h2", {}, text), action));
  }

  function paintBody(card) {
    reading.refresh(card);
    const key = view.diffError ? `error:${view.diffError}` : card.worktree ? (view.diff === null && !reading.waiting ? "loading" : `read:${reading.version}`) : "";
    if (key === shown) return;
    shown = key;
    if (view.diffError && view.diff === null) return empty(t("Couldn't load the changes"), h("button.btn", { type: "button", onclick: () => load() }, t("Try again")));
    if (key === "loading") return empty(t("Loading…"), null);
    if (!reading.files.length && !reading.waiting) return empty(t("No changes to review"), h("button.btn", { type: "button", onclick: () => pane.look("activity") }, icon("left"), t("Back to the task")));
    frame.classList.remove("bare");
    if (composing && !reading.files.some((file) => file.path === composing.path)) composing = null;
    frame.classList.toggle("mapped", reading.clusters.length > 0);
    const arrived = awaited && !reading.waiting;
    awaited = reading.waiting;
    if (reading.clusters.length) return showCluster(arrived || cluster().name !== drawn);
    replace(body, listed.element);
    listed.update(reading.files);
    paintHead();
  }

  function go({ cluster: index, path }) {
    if (path) listed.reveal(path);
    else if (index !== reading.picked || tab !== "code") pick(index);
    else centre.scrollTop = 0;
  }

  function land() {
    const { path, node = "", at: line = "" } = view.reviewing || {};
    if (!path || !reading.files.length) return;
    delete view.reviewing;
    const at = reading.clusters.findIndex((each) => each.files.some((file) => file.path === path));
    if (at >= 0) pick(at);
    listed.reveal(path, node, line);
  }

  function regain() {
    const kept = view.talk;
    if (!kept || !reading.files.length) return;
    delete view.talk;
    for (const [thread, text] of kept.replies) drafts.set(thread, text);
    for (const thread of talks()) if (drafts.has(thread.id)) listed.repaint(thread.path);
    const edited = threads().find((thread) => thread.id === kept.editing?.thread);
    const path = kept.composing?.path || edited?.path;
    if (!reading.files.some((file) => file.path === path)) return;
    goTo(path);
    if (kept.composing) compose({ ...kept.composing, fresh: true });
    if (edited) edit({ ...kept.editing, fresh: true }, edited.path);
  }

  function update() {
    const card = current();
    if (!card) return queueMicrotask(() => open({ name: "board" }));
    if (partly(card)) return;
    if (!primed) for (const thread of card.threads || []) for (const comment of thread.comments || []) known.add(comment.id);
    primed = true;
    if (card.worktree && view.diff === null && !view.diffError) {
      load(false);
      foresee();
    }
    if (lastState === "running" && card.state !== "running") load();
    lastState = card.state;
    const opinion = card.opinion?.state || "";
    if (lastRead === "running" && opinion !== "running") load();
    if (lastRead === "running" && opinion === "done" && !alone(card.opinion)) toast(t("Second opinion ready"));
    lastRead = opinion;
    paintBody(card);
    if (reading.files.length && view.print === card.gate?.print && inReview(card) && !unopened(card)) marked();
    paintTalk();
    paintTop(card);
    paintSide(card);
    land();
    regain();
  }

  function onKey(event) {
    if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return;
    const key = event.key.toLowerCase();
    const moves = { j: 1, k: -1 };
    if (moves[key] && event.shiftKey) hopTask(moves[key]);
    else if (!reading.files.length && !(reading.waiting && moves[key])) return;
    else if (moves[key] && reading.clusters.length) pick(reading.picked + moves[key]);
    else if (key === "m" && !event.shiftKey) pulled.merge();
    else if (key === "r" && !event.shiftKey && reading.clusters.length) markCluster();
    else if (key === "v" && tab !== "code") (tab = "code"), showCluster(false);
    else if (key === "v") listed.flip();
    else return;
    event.preventDefault();
  }

  function hide() {
    live = false;
    document.removeEventListener("keydown", onKey);
    tools.classList.remove("review-bar");
    replace(tools);
  }

  return {
    centre,
    go,
    update,
    show: () => {
      live = true;
      document.addEventListener("keydown", onKey);
      tools.classList.add("review-bar");
    },
    hide,
    destroy: () => {
      delete view.talking;
      hide();
      listed.destroy();
    },
  };
}
