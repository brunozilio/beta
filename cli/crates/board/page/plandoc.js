import { h } from "./dom.js";
import { commentable, commentList } from "./comments.js";
import { copyButton } from "./diffblock.js";
import { inline } from "./planparts.js";
import { planName } from "./planview.js";
import { t } from "./words.js";

export function planDoc(item, body) {
  return h("article.plan-doc", { "aria-label": t("Plan") }, h("header", {}, h("h2", { html: inline(planName(item) || t("Plan")) }), copyButton(item.plan)), h("div.plan-text", {}, body));
}

export function annotated(node, view, repaint) {
  const text = node?.querySelector(".plan-text");
  if (!text) return;
  node.append(commentable(text, view, repaint));
  const { comments } = view;
  if (!comments.length) return;
  node.append(
    commentList(comments, (index) => {
      comments.splice(index, 1);
      repaint();
    }),
  );
}
