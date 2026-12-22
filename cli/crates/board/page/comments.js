import { h, icon } from "./dom.js";
import { t } from "./words.js";

function mark(root, quote, number) {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const texts = [];
  let whole = "";
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    texts.push({ node, from: whole.length });
    whole += node.data;
  }
  const at = whole.indexOf(quote);
  if (at < 0) return;
  const end = at + quote.length;
  let last = null;
  for (const { node, from } of texts) {
    const to = from + node.data.length;
    if (to <= at || from >= end) continue;
    const range = document.createRange();
    range.setStart(node, Math.max(0, at - from));
    range.setEnd(node, Math.min(node.data.length, end - from));
    const wrap = h("mark.cmt");
    range.surroundContents(wrap);
    last = wrap;
  }
  if (last) last.after(h("span.cmt-badge", {}, String(number)));
}

export function commentable(prose, view, repaint) {
  const comments = (view.comments ||= []);
  comments.forEach((comment, index) => mark(prose, comment.quote, index + 1));
  const layer = h("div.cmt-layer");

  function place(element, rect) {
    const box = prose.parentElement.getBoundingClientRect();
    element.style.left = `${Math.max(8, rect.left - box.left)}px`;
    element.style.top = `${rect.bottom - box.top + 6}px`;
  }

  function editor(quote, rect, kept) {
    const field = h("textarea", { rows: 3, placeholder: t("Your feedback"), "aria-label": t("Your comment") });
    const add = h("button.btn.blue", { disabled: true }, t("Add comment"));
    const close = () => {
      view.commenting = null;
      layer.replaceChildren();
    };
    const save = () => {
      const text = field.value.trim();
      if (!text) return;
      comments.push({ quote, text });
      close();
      repaint();
    };
    field.addEventListener("input", () => {
      view.commenting.text = field.value;
      add.disabled = !field.value.trim();
    });
    field.addEventListener("keydown", (event) => {
      if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) save();
      if (event.key === "Escape") {
        event.preventDefault();
        close();
      }
    });
    add.addEventListener("click", save);
    const pop = h(
      "div.cmt-pop",
      {},
      h("div.cmt-quote", {}, quote),
      field,
      h("div.cmt-actions", {}, h("button.btn.ghost", { onclick: close }, t("Cancel")), add),
    );
    layer.replaceChildren(pop);
    if (kept) Object.assign(pop.style, kept.at);
    else place(pop, rect);
    view.commenting = { quote, text: kept?.text ?? "", at: { left: pop.style.left, top: pop.style.top } };
    field.value = view.commenting.text;
    add.disabled = !field.value.trim();
    if (!kept) field.focus();
  }

  prose.addEventListener("mouseup", () => {
    setTimeout(() => {
      const selection = window.getSelection();
      const quote = selection?.toString().replace(/\s+/g, " ").trim() ?? "";
      if (!quote || !selection.rangeCount || !prose.contains(selection.anchorNode)) return;
      const rect = selection.getRangeAt(0).getBoundingClientRect();
      const button = h("button.cmt-add", { onmousedown: (event) => event.preventDefault(), onclick: () => editor(quote.slice(0, 2000), rect) }, t("Add comment"));
      layer.replaceChildren(button);
      place(button, rect);
    });
  });
  prose.addEventListener("mousedown", () => {
    if (layer.querySelector(".cmt-add")) layer.replaceChildren();
  });
  if (view.commenting) editor(view.commenting.quote, null, view.commenting);
  return layer;
}

export function commentList(comments, onRemove) {
  return h(
    "div.cmt-list",
    {},
    comments.map((comment, index) =>
      h(
        "div.cmt-item",
        {},
        h("span.cmt-num", {}, String(index + 1)),
        h("div.cmt-body", {}, h("div.cmt-said", {}, `“${comment.quote}”`), h("div", {}, comment.text)),
        onRemove ? h("button.icon-btn", { "data-tip": t("Remove the comment"), "aria-label": t("Remove the comment"), onclick: () => onRemove(index) }, icon("x")) : null,
      ),
    ),
  );
}
