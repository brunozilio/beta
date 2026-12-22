import { h, icon, replace } from "./dom.js";
import { api, attempt, card as cardOf, open, render, state, toast } from "./app.js";
import { docOf, linesOf, loadDiff } from "./diffs.js";
import { parse } from "./patch.js";
import { glyph } from "./glyphs.js";
import { toggleMenu } from "./menu.js";
import { typing } from "./rail.js";
import { composerView, face, threadView } from "./thread.js";
import { createFiles } from "./reviewdiff.js";
import { anchorOf, approveBlocked, bubblesView, fingerprint, mergeBlocked, METHODS, openOn, openThreads, pending, sendBlocked, totals, viewedNow } from "./reviewfiles.js";
import { many, t } from "./words.js";
import { changesView, clustersOf, flowsView, left, railView, reviewed, startOf, stepped, tabsOf, tabsView, waiting } from "./reviewmap.js";
import { shotsView } from "./reviewshots.js";
import { reviewStep } from "./nextstep.js";
import { createStep, keepFocus, nextOf } from "./reviewstep.js";
import { modelGroups, MODELS_WIDTH, SEARCHED } from "./modelmenu.js";
import { modelRows } from "./models.js";
import { keepReader, keptReader, opinionView, readerPick } from "./opinion.js";
import { neighbours } from "./stages.js";

const METHOD = "board.review.method";
const SHORT = { merge: () => t("Merge"), squash: () => t("Squash"), rebase: () => t("Rebase") };
const LABELS = { merge: () => t("Merge commit"), squash: () => t("Squash and merge"), rebase: () => t("Rebase and merge") };
const CHECKS = { passing: ["done", () => t("Checks passing")], failing: ["fail", () => t("Checks failing")], pending: ["wait", () => t("Checks running")] };

function read(key, fallback) {
  try {
    return JSON.parse(localStorage.getItem(key) || "null") ?? fallback;
  } catch {
    return fallback;
  }
}

function write(key, value) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    return;
  }
}

function gated(tag, { reason, label, run, extra = {} }, ...inside) {
  return h(tag, { type: "button", "aria-disabled": reason ? "true" : null, "data-tip": reason || null, "aria-label": label, onclick: () => !reason && run(), ...extra }, ...inside);
}

function delta(added, removed) {
  return h("span.rv-delta", {}, h("span.d-add", {}, `+${added}`), h("span.d-del", {}, `−${removed}`));
}

export function mountReview(root, id, pane = null, tools = null) {
  const view = docOf(id);
  const keys = { viewed: `board.review.viewed.${id}` };
  let viewed = read(keys.viewed, {});
  let files = [];
  let shown;
  let composing = null;
  let editing = null;
  let busy = "";
  let lastState = "";
  let lastRead = "";
  let talked = new Map();
  let clusters = [];
  let picked = -1;
  let tab = "code";
  const drafts = new Map();
  const known = new Set();
  let primed = false;
  const head = h("div.rv-head");
  const body = h("div.rv-body");
  const rail = h("aside.rv-rail");
  const centre = h("section.rv-main", { "aria-label": t("Changes") }, head, body);
  const side = h("aside.rv-side", { "aria-label": t("Notes") });
  const frame = h("div.rv", {}, rail, centre, side);
  root.append(frame);
  const open = (element) => ({ paint: () => (element.inert = false), shut: () => false, onShut: () => {} });
  const sides = () =>
    pane?.sides([
      { edge: "start", element: rail, fold: open(rail), show: t("Show clusters"), hide: t("Hide clusters"), count: () => `${counted().done}/${counted().all}` },
      { edge: "end", element: side, fold: open(side), show: t("Show notes"), hide: t("Hide notes") },
    ]);
  sides();
  tools?.classList.add("review-bar");

  const current = () => cardOf(id);
  const me = () => ({ id: state.me.id, name: state.me.name || state.person, photo: state.me.photo });
  const threads = () => current()?.threads || [];
  const can = () => Boolean(state.may?.approve);
  const seen = () => files.filter((file) => viewed[file.path]).length;
  const isViewed = (path) => Boolean(viewed[path]);
  const cluster = () => clusters[picked] || null;
  const reasonLeft = () => waiting(clusters, files, isViewed);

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
    threads,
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
      const found = openOn(threads(), file.path, anchor);
      if (!found) return compose({ path: file.path, ...anchor, text: "", fresh: true });
      focusReply(found);
    },
    viewed: isViewed,
    stale: (path) => Boolean(cluster()?.stale.includes(path)),
    setViewed: (path, on) => {
      setViewed([path], on);
      paintRail();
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

  function setViewed(paths, on) {
    for (const path of paths) {
      const file = files.find((each) => each.path === path);
      if (on && file) viewed[path] = fingerprint(file.text);
      else delete viewed[path];
    }
    write(keys.viewed, viewed);
  }

  function paintRail() {
    if (!clusters.length) return replace(rail);
    replace(rail, railView({ clusters, picked, start: startOf(view.map, clusters), viewed: isViewed, onPick: pick }));
  }

  function showCluster(fresh) {
    const now = cluster();
    if (!tabsOf(now).some(([each]) => each === tab)) tab = "code";
    paintRail();
    if (tab === "preview") replace(body, shotsView(id, now, view.map?.at));
    else if (tab === "flows") replace(body, flowsView(now));
    else {
      replace(body, listed.element);
      listed.update(now.files, fresh ? (now.files.find((file) => !isViewed(file.path)) || now.files[0]).path : "");
    }
    paintHead();
    paintTop(current());
    paintSide(current());
  }

  function pick(index) {
    if (!clusters.length) return;
    picked = stepped(clusters.length, index, 0);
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
    setViewed(paths, !undo);
    if (undo) return showCluster(true);
    if (tab === "code") listed.shut(paths);
    const next = clusters.findIndex((each) => !reviewed(each, isViewed));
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
    for (const thread of threads()) now.set(thread.path, `${now.get(thread.path) || ""}${JSON.stringify(thread)}`);
    const paths = new Set([...now.keys(), ...talked.keys()]);
    for (const path of paths) if (now.get(path) !== talked.get(path)) listed.repaint(path);
    talked = now;
  }

  async function load(force = true) {
    if (await loadDiff(id, force)) update();
  }

  function adopt(changed) {
    const card = current();
    if (card && changed?.id === card.id) Object.assign(card, changed);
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

  const approve = () => act("approve", () => api("POST", `/api/cards/${id}/move`, { column: "done" }), () => t("Moved to Done"));
  const deliver = () => act("deliver", () => api("POST", `/api/cards/${id}/deliver`), (done) => (done.pull ? t("Pull request #{} opened", done.pull.number) : t("Pushed the branch")));
  const method = () => (METHODS.includes(localStorage.getItem(METHOD)) ? localStorage.getItem(METHOD) : "merge");
  const merge = () => act("merge", () => api("POST", `/api/cards/${id}/merge`, { method: method() }), (done) => t("Pull request #{} merged", done.pull?.number ?? ""));

  function choose(anchor) {
    return toggleMenu({
      anchor,
      label: t("Merge method"),
      side: "top-end",
      groups: [{ items: METHODS.map((each) => ({ label: LABELS[each](), on: each === method(), run: () => (localStorage.setItem(METHOD, each), paintSide(current())) })) }],
    });
  }

  function chooseReader(anchor) {
    const rows = modelRows(view.readers, "", keptReader(view.readers));
    const pick = (model) => (keepReader(model), paintSide(current()));
    return toggleMenu({ anchor, label: t("Model for the second opinion"), side: "bottom-end", width: MODELS_WIDTH, search: rows.length > SEARCHED, placeholder: t("Search…"), groups: modelGroups(rows, pick) });
  }

  let shutReader = null;
  const readerButton = readerPick((anchor) => (shutReader = chooseReader(anchor)));

  function onFinding(finding, name) {
    const told = {
      fix: () => many("{} note sent to the agent", "{} notes sent to the agent", 1),
      ignore: () => void toast(t("Ignored"), { action: { label: t("Undo"), run: () => onFinding(finding, "restore") } }),
      restore: () => "",
    };
    act(`opinion:${name}`, () => api("POST", `/api/cards/${id}/finding`, { finding: finding.id, act: name }), told[name]);
  }

  function goTo(path, nodeId, at = "") {
    const inside = clusters.findIndex((each) => each.files.some((file) => file.path === path));
    if (inside >= 0 && (inside !== picked || tab !== "code")) pick(inside);
    pane?.settle?.();
    listed.reveal(path, nodeId, at);
  }

  const opined = (card) =>
    opinionView({
      card,
      opinion: card.opinion || null,
      print: view.print,
      readers: view.readers,
      reader: keptReader(view.readers),
      drive: Boolean(state.may.drive),
      busy: Boolean(busy),
      threads: threads(),
      clusters,
      files,
      onAsk: (model) => act("opinion", () => api("POST", `/api/cards/${id}/opinion`, { model }), () => ""),
      onStop: () => act("opinion", () => api("DELETE", `/api/cards/${id}/opinion`), () => ""),
      pick: readerButton,
      onFinding,
      onReveal: (finding) => goTo(finding.path, "", `${finding.side}:${finding.line}`),
    });

  const nextCluster = () => pick(clusters.findIndex((each) => !reviewed(each, isViewed)));

  const step = createStep({
    id,
    onMark: markCluster,
    onNext: nextCluster,
    onView: () => {
      const held = step.element.contains(document.activeElement);
      listed.viewNext();
      if (held) step.focus();
    },
    onOpen: deliver,
    onMerge: merge,
    onMethod: choose,
  });
  const talking = h("div.rv-talking", { tabindex: "-1" });

  function counted() {
    if (clusters.length) return { done: clusters.length - left(clusters, isViewed), all: clusters.length, clustered: true, here: Boolean(cluster() && reviewed(cluster(), isViewed)) };
    return { done: seen(), all: files.length, clustered: false, here: false };
  }

  function quietActions(card, waiting) {
    if (!state.may.drive) return null;
    const approveWhy = approveBlocked(card, state.may) || (card.pull?.state === "MERGED" ? "" : reasonLeft());
    return [
      gated("button.btn.ghost.rv-approve", { reason: approveWhy, label: t("Approve"), run: approve, extra: { "data-focus": "step:approve" } }, icon("check"), t("Approve")),
      gated("button.btn.ghost.danger.rv-request", { reason: sendBlocked(waiting, state.may), label: t("Request changes"), run: () => send(true), extra: { "data-focus": "step:request" } }, icon("x"), busy === "request" ? t("Sending…") : t("Request changes")),
    ];
  }

  function paintNext(card) {
    if (!card || !files.length || busy) return pane?.next?.(null);
    const notes = openThreads(threads()).filter(pending).length;
    const decide = () => pane.reveal("end");
    const steps = {
      mark: { label: t("Mark reviewed"), run: markCluster },
      next: { label: t("Next cluster"), run: nextCluster },
      view: { label: t("Mark as viewed"), run: () => listed.viewNext() },
      send: { label: many("Send {} note", "Send {} notes", notes), run: () => send(false) },
      open: { label: t("Open pull request"), run: decide },
      merge: { label: t("Merge"), run: decide },
    };
    pane?.next?.(steps[reviewStep(nextOf({ card, may: state.may, ...counted() }), !sendBlocked(notes, state.may))]);
  }

  function paintSide(card) {
    paintNext(card);
    if (!card || !files.length) return replace(side);
    const open = openThreads(threads());
    const waiting = open.filter(pending);
    const sendLabel = many("Send {} note", "Send {} notes", waiting.length);
    if (step.element.parentNode !== side) replace(side, talking, step.element);
    keepFocus(talking, () =>
      replace(
        talking,
        opined(card),
        changesView(cluster()),
        h(
          "section.rv-notes",
          {},
          h("header.rv-notes-head", {}, h("h2", {}, t("Notes")), h("span.rv-count", { "aria-label": many("{} open thread", "{} open threads", open.length) }, String(open.length))),
          open.length ? bubblesView(open, { face: (by) => face(by, true), waiting: pending, onReveal: (thread) => goTo(thread.path, `rv-thread-${thread.id}`) }) : null,
          waiting.length ? gated("button.btn.rv-send", { reason: sendBlocked(waiting.length, state.may), label: sendLabel, run: () => send(false), extra: { "data-focus": "send" } }, icon("arrowUp"), busy === "send" ? t("Sending…") : sendLabel) : null,
        ),
      ),
    );
    if (!talking.contains(readerButton)) shutReader?.(false);
    step.update({ card, may: state.may, busy, method: { short: SHORT[method()](), long: LABELS[method()]() }, ...counted() }, quietActions(card, waiting.length));
  }

  function paintHead() {
    if (!files.length) return replace(head);
    const now = cluster();
    if (now) {
      const sum = totals(now.files);
      const seenHere = now.files.filter((file) => isViewed(file.path)).length;
      return replace(
        head,
        h("h1.rv-title", { title: now.name }, now.name),
        h("span.rv-meta", {}, many("{} file", "{} files", now.files.length), delta(sum.added, sum.removed)),
        tabsView({ cluster: now, tab, seen: seenHere, onTab: (next) => ((tab = next), showCluster(false)) }),
      );
    }
    const sum = totals(files);
    replace(
      head,
      h("h1.rv-title", {}, t("Changes")),
      h("span.rv-meta", {}, many("{} file", "{} files", files.length), delta(sum.added, sum.removed)),
    );
  }

  function paintTop(card) {
    if (!tools || !card) return;
    const pull = card.pull;
    const sum = totals(files);
    const added = Number.isFinite(pull?.additions) ? pull.additions : sum.added;
    const removed = Number.isFinite(pull?.deletions) ? pull.deletions : sum.removed;
    const check = CHECKS[pull?.checks];
    const source = pull
      ? h(`span.rv-source.${pull.state === "MERGED" ? "merged" : pull.state === "OPEN" ? "open" : "closed"}`, {}, icon(pull.state === "MERGED" ? "merged" : "pull"), `#${pull.number}`)
      : h("span.rv-source", {}, icon("git"), t("Working changes"));
    replace(
      tools,
      files.length || pull ? [source, delta(added, removed)] : null,
      check ? h(`span.rv-checks.${pull.checks}`, { "data-tip": check[1](), "aria-label": check[1](), role: "img" }, glyph(check[0], 14)) : null,
      files.length ? progress() : null,
      pull ? h("a.btn.rv-pr", { href: pull.url, target: "_blank", rel: "noreferrer" }, t("View PR"), glyph("out", 14)) : null,
    );
  }

  function progress() {
    const { done, all, clustered } = counted();
    const tip = clustered ? t("{} of {} clusters reviewed", done, all) : t("{} of {} viewed", done, all);
    return h("span.rv-progress", { "data-tip": tip }, `${done}/${all}`, h("span.rv-bar", { "aria-hidden": "true" }, h("i", { style: { width: `${(done / all) * 100}%` } })));
  }

  function back() {
    if (pane) pane.look("activity");
    else open({ name: "card", id });
  }

  function empty(text, action) {
    frame.classList.add("bare");
    frame.classList.remove("mapped");
    clusters = [];
    replace(rail);
    replace(head);
    replace(side);
    replace(body, h("div.rv-none", {}, h("div.rv-none-art", { "aria-hidden": "true" }, h("span"), h("span", {}, h("i"), h("i"), h("i"))), h("h2", {}, text), action));
  }

  function paintBody(card) {
    const key = view.diffError ? `error:${view.diffError}` : card.worktree ? `${view.diff}\n${JSON.stringify(view.map)}` : "";
    if (key === shown) return;
    shown = key;
    if (view.diffError && view.diff === null) return empty(t("Couldn't load the changes"), h("button.btn", { type: "button", onclick: () => load() }, t("Try again")));
    if (card.worktree && view.diff === null) return empty(t("Loading…"), null);
    files = parse(card.worktree ? view.diff : "");
    if (!files.length) {
      files = [];
      return empty(t("No changes to review"), h("button.btn", { type: "button", onclick: back }, icon("left"), t("Back to the task")));
    }
    frame.classList.remove("bare");
    viewed = viewedNow(viewed, files);
    write(keys.viewed, viewed);
    if (composing && !files.some((file) => file.path === composing.path)) composing = null;
    const named = cluster()?.name;
    clusters = clustersOf(view.map, files);
    frame.classList.toggle("mapped", clusters.length > 0);
    if (rail.hidden !== !clusters.length) (rail.hidden = !clusters.length), sides();
    if (clusters.length) {
      const kept = clusters.findIndex((each) => each.name === named);
      const fresh = kept < 0;
      picked = fresh ? startOf(view.map, clusters) : kept;
      return showCluster(fresh);
    }
    picked = -1;
    replace(rail);
    replace(body, listed.element);
    listed.update(files);
    paintHead();
  }

  function land() {
    const path = view.reviewing;
    if (!path || !files.length) return;
    delete view.reviewing;
    const at = clusters.findIndex((each) => each.files.some((file) => file.path === path));
    if (at >= 0) pick(at);
    listed.reveal(path);
  }

  function update() {
    const card = current();
    if (!card) return queueMicrotask(() => open({ name: "board" }));
    if (!primed) for (const thread of card.threads || []) for (const comment of thread.comments || []) known.add(comment.id);
    primed = true;
    if (card.worktree && view.diff === null && !view.diffError) load(false);
    if (lastState === "running" && card.state !== "running") load();
    lastState = card.state;
    const reading = card.opinion?.state || "";
    if (lastRead === "running" && reading !== "running") load();
    if (lastRead === "running" && reading === "done") toast(t("Second opinion ready"));
    lastRead = reading;
    paintBody(card);
    paintTalk();
    paintTop(card);
    paintSide(card);
    land();
  }

  function hop(by) {
    const { prev, next } = neighbours(state, id);
    const target = by < 0 ? prev : next;
    if (target && pane) pane.show(target.id);
  }

  function merging() {
    const card = current();
    if (card?.pull && card.pull.state !== "MERGED" && !mergeBlocked(card, state.may) && !reasonLeft()) merge();
  }

  function onKey(event) {
    if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return;
    const key = event.key.toLowerCase();
    const moves = { j: 1, k: -1 };
    if (moves[key] && event.shiftKey) hop(moves[key]);
    else if (!files.length) return;
    else if (moves[key] && clusters.length) pick(picked + moves[key]);
    else if (key === "m" && !event.shiftKey) merging();
    else if (key === "r" && !event.shiftKey && clusters.length) markCluster();
    else if (key === "v" && tab !== "code") (tab = "code"), showCluster(false);
    else if (key === "v") listed.flip();
    else return;
    event.preventDefault();
  }
  document.addEventListener("keydown", onKey);

  return {
    update,
    destroy: () => {
      document.removeEventListener("keydown", onKey);
      listed.destroy();
      tools?.classList.remove("review-bar");
    },
  };
}
