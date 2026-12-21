import { h, icon, replace } from "./dom.js";
import { api, attempt, card as cardOf, open, render, state, toast } from "./app.js";
import { parse } from "./patch.js";
import { glyph } from "./glyphs.js";
import { openMenu } from "./menu.js";
import { typing } from "./rail.js";
import { composerView } from "./thread.js";
import { createFiles } from "./reviewdiff.js";
import { anchorOf, approveBlocked, deliverBlocked, fingerprint, mergeBlocked, messageOf, METHODS, queued, sendBlocked, stale, totals, viewedNow } from "./reviewfiles.js";
import { many, t } from "./words.js";

const METHOD = "board.review.method";
const loaded = {};
const LABELS = { merge: () => t("Create a merge commit"), squash: () => t("Squash and merge"), rebase: () => t("Rebase and merge") };
const BUTTONS = { merge: () => t("Merge"), squash: () => t("Squash and merge"), rebase: () => t("Rebase and merge") };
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

export function mountReview(root, id, tools) {
  const view = (loaded[id] ||= { diff: null, error: "", loading: false });
  const keys = { notes: `board.review.notes.${id}`, viewed: `board.review.viewed.${id}` };
  let notes = read(keys.notes, []);
  let viewed = read(keys.viewed, {});
  let files = [];
  let shown;
  let composing = null;
  let busy = "";
  let lastState = "";
  const head = h("div.rv-head");
  const body = h("div.rv-body");
  const centre = h("section.rv-main", { "aria-label": t("Changes") }, head, body);
  const side = h("aside.rv-side", { "aria-label": t("Notes") });
  const frame = h("div.rv", {}, centre, side);
  root.append(frame);
  tools?.classList.add("review-bar");

  const current = () => cardOf(id);
  const saveNotes = () => write(keys.notes, notes);
  const seen = () => files.filter((file) => viewed[file.path]).length;

  const listed = createFiles({
    notes: () => notes,
    composing: () => composing,
    composer: () =>
      composerView({
        text: composing.text,
        editing: Boolean(composing.id),
        by: state.person,
        onInput: (text) => (composing.text = text),
        onSave: keep,
        onCancel: () => compose(null),
      }),
    compose: (file, line) => compose({ path: file.path, ...anchorOf(line), code: line.text, print: fingerprint(file.text), text: "" }),
    viewed: (path) => Boolean(viewed[path]),
    setViewed: (path, on) => {
      const file = files.find((each) => each.path === path);
      if (on && file) viewed[path] = fingerprint(file.text);
      else delete viewed[path];
      write(keys.viewed, viewed);
      paintHead();
      paintTop(current());
    },
    handlers: {
      onEdit: (note) => compose({ ...note }),
      onRemove: (note) => {
        notes = notes.filter((each) => each.id !== note.id);
        saveNotes();
        changedNotes(note.path);
      },
    },
  });

  function compose(next) {
    const before = composing?.path;
    composing = next;
    if (before && before !== next?.path) listed.repaint(before);
    if (next) listed.repaint(next.path);
  }

  function keep(text) {
    const at = Date.now();
    const path = composing.path;
    if (composing.id) notes = notes.map((note) => (note.id === composing.id ? { ...note, text, at } : note));
    else notes = [...notes, { ...composing, id: `${at.toString(36)}-${Math.random().toString(36).slice(2, 8)}`, text, by: state.person, at }];
    composing = null;
    saveNotes();
    changedNotes(path);
  }

  function changedNotes(path) {
    listed.repaint(path);
    paintSide(current());
  }

  async function load() {
    if (view.loading) return;
    view.loading = true;
    const found = await api("GET", `/api/cards/${id}/diff`).then(
      (answer) => ({ diff: answer.diff ?? "", error: "" }),
      (error) => ({ diff: view.diff, error: error.message || String(error) }),
    );
    Object.assign(view, found, { loading: false });
    update();
  }

  function adopt(changed) {
    const card = current();
    if (card && changed?.id === card.id) Object.assign(card, changed);
    render();
  }

  async function send(requested) {
    const waiting = queued(notes);
    if (!waiting.length || busy) return;
    busy = requested ? "request" : "send";
    paintSide(current());
    const done = await attempt(() => api("POST", `/api/cards/${id}/message`, { text: messageOf(waiting, requested) }));
    busy = "";
    if (done) {
      const sent = Date.now();
      const ids = new Set(waiting.map((note) => note.id));
      notes = notes.map((note) => (ids.has(note.id) ? { ...note, sent } : note));
      saveNotes();
      toast(many("{} note sent to the agent", "{} notes sent to the agent", waiting.length));
      for (const path of new Set(waiting.map((note) => note.path))) listed.repaint(path);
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
      toast(told(done));
      adopt(done);
    }
    paintSide(current());
  }

  const approve = () => act("approve", () => api("POST", `/api/cards/${id}/move`, { column: "done" }), () => t("Moved to Done"));
  const deliver = () => act("deliver", () => api("POST", `/api/cards/${id}/deliver`), (done) => (done.pull ? t("Pull request #{} opened", done.pull.number) : t("Pushed the branch")));
  const method = () => (METHODS.includes(localStorage.getItem(METHOD)) ? localStorage.getItem(METHOD) : "merge");
  const merge = () => act("merge", () => api("POST", `/api/cards/${id}/merge`, { method: method() }), (done) => t("Pull request #{} merged", done.pull?.number ?? ""));

  function pick(anchor) {
    openMenu({
      anchor,
      label: t("Merge method"),
      side: "top-end",
      groups: [{ items: METHODS.map((each) => ({ label: LABELS[each](), on: each === method(), run: () => (localStorage.setItem(METHOD, each), paintSide(current())) })) }],
    });
  }

  function merger(card) {
    const pull = card.pull;
    if (!pull) {
      const reason = deliverBlocked(card, state.may);
      return [gated("button.btn.primary.rv-wide", { reason, label: t("Open pull request"), run: deliver }, icon("pull"), busy === "deliver" ? t("Opening…") : t("Open pull request")), reason];
    }
    if (pull.state === "MERGED") return [h("div.rv-merged", { role: "status" }, icon("merged"), t("Merged"), h("span", {}, `#${pull.number}`)), ""];
    const reason = mergeBlocked(card, state.may);
    const chevron = h(`button.btn${reason ? "" : ".primary"}.rv-method`, { type: "button", "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": t("Merge method"), "data-tip": t("Merge method"), onclick: () => pick(chevron) }, icon("down"));
    const main = gated("button.btn.primary.rv-merge-main", { reason, label: BUTTONS[method()](), run: merge }, icon("merged"), busy === "merge" ? t("Merging…") : BUTTONS[method()]());
    return [h("div.rv-merge", { role: "group", "aria-label": t("Merge") }, main, chevron), reason];
  }

  function paintSide(card) {
    if (!card || !files.length) return replace(side);
    const waiting = queued(notes);
    const blocked = sendBlocked(waiting.length, state.may);
    const [action, why] = merger(card);
    const approveWhy = approveBlocked(card, state.may);
    const requestWhy = sendBlocked(waiting.length, state.may);
    replace(
      side,
      h(
        "section.rv-notes",
        {},
        h("header.rv-notes-head", {}, h("h2", {}, t("Notes")), h("span.rv-count", { "aria-label": many("{} note", "{} notes", waiting.length) }, String(waiting.length))),
        waiting.length
          ? h(
              "ol.rv-queue",
              {},
              waiting.map((note) =>
                h(
                  "li",
                  {},
                  h(
                    "button.rv-queued",
                    { type: "button", onclick: () => listed.reveal(note.path, `rv-note-${note.id}`) },
                    h("span.rv-queued-where", {}, `${note.path.split("/").pop()}:${note.line}`),
                    h("span.rv-queued-text", {}, note.text),
                  ),
                ),
              ),
            )
          : h("p.rv-quiet", {}, t("No notes yet")),
        gated("button.btn.rv-send", { reason: blocked, label: t("Send notes"), run: () => send(false) }, icon("arrowUp"), busy === "send" ? t("Sending…") : waiting.length ? many("Send {} note", "Send {} notes", waiting.length) : t("Send notes")),
      ),
      h(
        "div.rv-verdict",
        {},
        action,
        why ? h("p.rv-why", { role: "status" }, why) : null,
        h(
          "div.rv-verdict-row",
          {},
          gated("button.btn.ghost.rv-approve", { reason: approveWhy, label: t("Approve and close"), run: approve, extra: approveWhy ? {} : { "data-tip": card.pull ? t("Moves the task to Done; the pull request stays as it is on GitHub") : t("Moves the task to Done without a pull request") } }, icon("check"), t("Approve and close")),
          gated("button.btn.ghost.danger.rv-request", { reason: requestWhy, label: t("Request changes"), run: () => send(true), extra: requestWhy ? {} : { "data-tip": t("Sends the notes to the agent and asks for changes") } }, icon("x"), busy === "request" ? t("Sending…") : t("Request changes")),
        ),
      ),
    );
  }

  function paintHead() {
    if (!files.length) return replace(head);
    const sum = totals(files);
    const done = seen();
    replace(
      head,
      h("h1.rv-title", {}, t("Changes")),
      h("span.rv-meta", {}, many("{} file", "{} files", files.length), delta(sum.added, sum.removed)),
      h(`span.rv-count-viewed${done === files.length ? ".all" : ""}`, { "aria-live": "polite" }, t("{} of {} viewed", done, files.length)),
      h("span.rv-bar", { "aria-hidden": "true" }, h("i", { style: { width: `${files.length ? (done / files.length) * 100 : 0}%` } })),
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
      ? h("span.rv-source", {}, icon(pull.state === "MERGED" ? "merged" : "pull"), `#${pull.number}`)
      : h("span.rv-source", {}, icon("git"), t("Working changes"));
    replace(
      tools,
      files.length || pull ? [source, delta(added, removed)] : null,
      check ? h(`span.rv-checks.${pull.checks}`, { "data-tip": check[1](), "aria-label": check[1](), role: "img" }, glyph(check[0], 14)) : null,
      files.length ? h("span.rv-progress", { "data-tip": t("{} of {} viewed", seen(), files.length) }, `${seen()}/${files.length}`, h("span.rv-bar", { "aria-hidden": "true" }, h("i", { style: { width: `${(seen() / files.length) * 100}%` } }))) : null,
      pull ? h("a.btn.rv-pr", { href: pull.url, target: "_blank", rel: "noreferrer" }, t("View PR"), icon("external")) : null,
    );
  }

  function paintCrumbs(card) {
    const crumbs = tools?.parentElement?.querySelector(".crumbs");
    if (!crumbs || !card) return;
    const sep = () => h("span.crumb-sep", { "aria-hidden": "true" }, icon("right"));
    replace(
      crumbs,
      h("button.crumb", { type: "button", onclick: () => open({ name: "board" }) }, t("Board")),
      sep(),
      h("button.crumb", { type: "button", title: card.title, onclick: () => open({ name: "card", id }) }, [card.key, card.title].filter(Boolean).join(" ")),
      sep(),
      h("span.crumb-title", { "aria-current": "page" }, t("Review")),
    );
  }

  function empty(text, action) {
    frame.classList.add("bare");
    replace(head);
    replace(side);
    replace(body, h("div.rv-none", {}, h("div.rv-none-art", { "aria-hidden": "true" }, h("span"), h("span", {}, h("i"), h("i"), h("i"))), h("h2", {}, text), action));
  }

  function paintBody(card) {
    const key = view.error ? `error:${view.error}` : card.worktree ? view.diff : "";
    if (key === shown) return;
    shown = key;
    if (view.error && view.diff === null) return empty(t("Couldn't load the changes"), h("button.btn", { type: "button", onclick: load }, t("Try again")));
    if (card.worktree && view.diff === null) return empty(t("Loading…"), null);
    files = parse(card.worktree ? view.diff : "");
    if (!files.length) {
      files = [];
      return empty(t("No changes to review"), h("button.btn", { type: "button", onclick: () => open({ name: "card", id }) }, icon("left"), t("Back to the task")));
    }
    frame.classList.remove("bare");
    viewed = viewedNow(viewed, files);
    write(keys.viewed, viewed);
    notes = stale(notes, files);
    saveNotes();
    if (composing && !files.some((file) => file.path === composing.path && fingerprint(file.text) === composing.print)) composing = null;
    replace(body, listed.element);
    listed.update(files);
    paintHead();
  }

  function update() {
    if (state.view.name === "review" && state.view.id !== id) return queueMicrotask(() => render(true));
    const card = current();
    if (!card) return queueMicrotask(() => open({ name: "board" }));
    if (card.worktree && view.diff === null && !view.error) load();
    if (lastState === "running" && card.state !== "running") load();
    lastState = card.state;
    paintBody(card);
    paintCrumbs(card);
    paintTop(card);
    paintSide(card);
  }

  function onKey(event) {
    if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return;
    if (event.key !== "v" && event.key !== "V") return;
    event.preventDefault();
    listed.flip();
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
