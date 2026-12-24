import { h, icon, replace, split } from "./dom.js";
import { fileBody, said, stateOf } from "./changes.js";
import { glyph } from "./glyphs.js";
import { talkView } from "./thread.js";
import { anchorOf, keyOf, openThreads, rowsOf, SPLIT_AT } from "./reviewfiles.js";
import { t } from "./words.js";

const BADGES = { added: () => t("New"), deleted: () => t("Deleted"), renamed: () => t("Renamed") };
const still = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

function tokensOf(file, base) {
  const lines = file.hunks.flatMap((hunk) => hunk.lines);
  let next = 0;
  return [...base.children].map((node) => (node.classList.contains("cgap-zone") ? { gap: node } : { line: lines[next++], row: node, html: node.querySelector(".t")?.innerHTML || " " }));
}

function runs(tokens) {
  const parts = [];
  let run = [];
  for (const token of tokens) {
    if (!token.gap) {
      run.push(token);
      continue;
    }
    if (run.length) parts.push(run);
    parts.push(token);
    run = [];
  }
  if (run.length) parts.push(run);
  return parts;
}

export function createFiles(ctx) {
  const list = h("div.rv-files");
  let files = [];
  let open = new Set();
  let current = "";
  let wide = false;
  const cards = new Map();
  const watch = typeof ResizeObserver === "function" ? new ResizeObserver(measure) : null;
  watch?.observe(list);

  function measure() {
    if (!list.clientWidth) return;
    const next = list.clientWidth >= SPLIT_AT;
    if (next === wide) return;
    wide = next;
    for (const path of open) repaint(path);
  }

  function plus(file, line) {
    if (!ctx.can()) return null;
    const anchor = anchorOf(line);
    const label = t("Comment on line {}", anchor.line);
    return h("button.rv-add", { type: "button", "aria-label": label, "data-tip": label, "data-side": "top", onclick: () => ctx.compose(file, line) }, icon("plus"));
  }

  function talk(file, line, side) {
    const key = keyOf(anchorOf(line));
    const composing = ctx.composing();
    const writing = composing && composing.path === file.path && keyOf(composing) === key;
    const threads = ctx.threads().filter((thread) => !thread.outdated && thread.path === file.path && keyOf(thread) === key);
    if (!threads.length && !writing) return null;
    return talkView({ side, children: [threads.map(ctx.thread), writing ? ctx.composer() : null] });
  }

  function outdated(file) {
    const threads = ctx.threads().filter((thread) => thread.outdated && thread.path === file.path);
    if (!threads.length) return null;
    return talkView({ side: "wide.rv-was", children: threads.map(ctx.thread) });
  }

  const changed = (token) => token && token.line.kind !== "ctx";

  const atOf = (line) => (line.kind === "ctx" ? null : keyOf(anchorOf(line)));

  function half(file, token, side) {
    if (!token) return h("div.snip.none", { "aria-hidden": "true" });
    const { line } = token;
    const kind = line.kind === "ctx" ? "keep" : line.kind;
    return h(
      `div.snip.${kind}${changed(token) && ctx.can() ? ".can" : ""}`,
      { "data-at": atOf(line) },
      h("span.n", {}, String(side === "old" ? line.old : line.new)),
      h("span.s", {}, line.kind === "add" ? "+" : line.kind === "del" ? "−" : ""),
      h("span.t", { html: token.html }),
      changed(token) ? plus(file, line) : null,
    );
  }

  function splitView(file, tokens) {
    return h(
      "div.snippet.cdiff.rv-split",
      {},
      runs(tokens).map((part) =>
        part.gap
          ? part.gap
          : rowsOf(part).map((row) => [
              h("div.rv-row", {}, half(file, row.left, "old"), half(file, row.right, "new")),
              changed(row.left) ? talk(file, row.left.line, "left") : null,
              changed(row.right) ? talk(file, row.right.line, "right") : null,
            ]),
      ),
    );
  }

  function unifiedView(file, tokens) {
    return h(
      "div.snippet.cdiff.rv-unified",
      {},
      tokens.map((token) => {
        if (token.gap) return token.gap;
        if (!changed(token)) return token.row;
        token.row.classList.toggle("can", ctx.can());
        token.row.dataset.at = atOf(token.line);
        token.row.querySelector(".rv-add")?.remove();
        const add = plus(file, token.line);
        if (add) token.row.append(add);
        return [token.row, talk(file, token.line, "wide")];
      }),
    );
  }

  function body(file) {
    const state = stateOf(file);
    if (state) return [outdated(file), h("div.cstate", {}, state)];
    const tokens = tokensOf(file, fileBody(file, ctx.lines));
    return [outdated(file), wide ? splitView(file, tokens) : unifiedView(file, tokens)];
  }

  function cardOf(file, index) {
    const shown = open.has(file.path);
    const seen = ctx.viewed(file.path);
    const { base, dir } = split(file.path);
    const count = openThreads(ctx.threads()).filter((thread) => thread.path === file.path).length;
    const fold = `rv-fold-${index}`;
    const check = h("input", { type: "checkbox", checked: seen, onchange: (event) => mark(file.path, event.target.checked) });
    const card = h(
      `article.rv-file${shown ? ".open" : ""}${seen ? ".viewed" : ""}${current === file.path ? ".current" : ""}`,
      { "data-path": file.path, onfocusin: () => focusOn(file.path) },
      h(
        "header.rv-file-head",
        {},
        h(
          "button.rv-file-toggle",
          { type: "button", "aria-description": said(file), "aria-expanded": String(shown), "aria-controls": fold, onclick: () => toggle(file.path) },
          h("span.rv-caret", {}, glyph("chevron", 12)),
          h("span.rv-path", {}, dir ? h("span", {}, `${dir}/`) : null, base),
          file.conflict ? h("span.rv-badge.rv-stale", {}, t("Conflict")) : null,
          BADGES[file.status] ? h("span.rv-badge", {}, BADGES[file.status]()) : null,
          ctx.stale?.(file.path) ? h("span.rv-badge.rv-stale", {}, t("Changed since")) : null,
          count && !shown ? h("span.rv-file-talk", { "aria-label": t("{} open threads", count) }, String(count)) : null,
        ),
        h("span.rv-delta", {}, h("span.d-add", {}, `+${file.added}`), h("span.d-del", {}, `−${file.removed}`)),
        h("label.rv-viewed", { "data-tip": t("Mark as viewed"), "data-keys": "V" }, check, h("span.rv-check", { "aria-hidden": "true" }, glyph("check", 12)), h("span.rv-to", {}, t("Mark as viewed")), h("span.rv-seen", {}, t("Viewed")), h("kbd.rv-viewed-key", { "aria-hidden": "true" }, "V")),
      ),
      shown ? h("div.rv-fold", { id: fold }, body(file)) : null,
    );
    return card;
  }

  function repaint(path) {
    const index = files.findIndex((file) => file.path === path);
    const old = cards.get(path);
    if (index < 0 || !old) return;
    const active = old.contains(document.activeElement) ? document.activeElement : null;
    const focused = active?.className || "";
    const key = active?.getAttribute?.("data-focus") || "";
    const caret = key && typeof active.selectionStart === "number" ? [active.selectionStart, active.selectionEnd] : null;
    const next = cardOf(files[index], index);
    old.replaceWith(next);
    cards.set(path, next);
    if (focused.includes("rv-file-toggle")) next.querySelector(".rv-file-toggle")?.focus({ preventScroll: true });
    const again = key ? [...next.querySelectorAll("[data-focus]")].find((each) => each.getAttribute("data-focus") === key) : null;
    if (!again) return;
    again.focus({ preventScroll: true });
    if (caret) again.setSelectionRange(...caret);
  }

  function focusOn(path) {
    if (current === path) return;
    const before = current;
    current = path;
    cards.get(before)?.classList.remove("current");
    cards.get(path)?.classList.add("current");
    ctx.onCurrent?.(path);
  }

  function toggle(path, shown = !open.has(path)) {
    shown ? open.add(path) : open.delete(path);
    focusOn(path);
    repaint(path);
  }

  function mark(path, seen) {
    ctx.setViewed(path, seen);
    if (!seen) return repaint(path);
    open.delete(path);
    repaint(path);
    const at = files.findIndex((file) => file.path === path);
    const next = [...files.slice(at + 1), ...files.slice(0, at)].find((file) => !ctx.viewed(file.path));
    if (!next) return;
    open.add(next.path);
    focusOn(next.path);
    repaint(next.path);
    const card = cards.get(next.path);
    card?.querySelector(".rv-file-toggle")?.focus({ preventScroll: true });
    card?.scrollIntoView({ block: "start", behavior: still() ? "auto" : "smooth" });
  }

  function update(next, opening = "") {
    const first = !files.length;
    files = next;
    open = new Set([...open].filter((path) => files.some((file) => file.path === path)));
    if (opening) open.add(opening);
    else if (first && files.length) open.add(files[0].path);
    if (opening) current = opening;
    else if (!files.some((file) => file.path === current)) current = files[0]?.path || "";
    ctx.onCurrent?.(current);
    cards.clear();
    replace(
      list,
      files.map((file, index) => {
        const card = cardOf(file, index);
        cards.set(file.path, card);
        return card;
      }),
    );
    measure();
  }

  function hit(row) {
    for (const each of list.querySelectorAll(".rv-hit")) each.classList.remove("rv-hit");
    row.classList.add("rv-hit");
    row.addEventListener("animationend", () => row.classList.remove("rv-hit"), { once: true });
  }

  function reveal(path, nodeId = "", at = "") {
    if (open.has(path)) focusOn(path);
    else toggle(path, true);
    const row = at && [...(cards.get(path)?.querySelectorAll("[data-at]") || [])].find((each) => each.dataset.at === at);
    const node = (nodeId && document.getElementById(nodeId)) || row;
    if (row) hit(row);
    (node || cards.get(path))?.scrollIntoView({ block: node ? "center" : "start", behavior: still() ? "auto" : "smooth" });
  }

  return {
    element: list,
    update,
    repaint,
    reveal,
    viewNext: () => {
      const path = ctx.viewed(current) ? files.find((file) => !ctx.viewed(file.path))?.path : current;
      if (path) mark(path, true);
    },
    flip: () => current && mark(current, !ctx.viewed(current)),
    shut: (paths) => {
      for (const path of paths) open.delete(path);
      for (const path of paths) repaint(path);
    },
    destroy: () => watch?.disconnect(),
  };
}
