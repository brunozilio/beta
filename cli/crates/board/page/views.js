import { card, render } from "./app.js";
import { docOf, loadDiff } from "./diffs.js";
import { mountReview } from "./review.js";
import { changed } from "./stages.js";
import { mountSession } from "./session.js";
import { t } from "./words.js";

function ready(id) {
  const doc = docOf(id);
  if (card(id)?.worktree && !doc.diffAt) loadDiff(id).then(() => render());
  return changed(card(id), doc);
}

export const VIEWS = [
  { id: "activity", route: "task", title: () => t("Activity|view"), glyph: "lines", needs: "task", talks: true, ready: () => true, mount: mountSession },
  { id: "review", route: "review", title: () => t("Review|view"), glyph: "diff", needs: "task", stage: "review", ready, mount: mountReview },
];

export const viewOf = (id) => VIEWS.find((view) => view.id === id) || null;

export function otherOf(look, id) {
  const now = viewOf(look);
  return VIEWS.find((view) => view !== now && view.needs === now?.needs && view.ready(id)) || null;
}
