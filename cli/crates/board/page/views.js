import { card, render } from "./app.js";
import { createChanges } from "./changes.js";
import { docOf, loadDiff } from "./diffs.js";
import { changed } from "./stages.js";
import { mountSession } from "./session.js";
import { t } from "./words.js";

function mountDiff(root, id) {
  const doc = docOf(id);
  const refresh = (force) => loadDiff(id, force).then((loaded) => loaded && update());
  const changes = createChanges({ refresh: () => refresh(true) });
  changes.element.classList.add("whole");
  root.append(changes.element);

  function update() {
    if (doc.diff === null && !doc.diffError) refresh(false);
    changes.update({ diff: doc.diff, error: doc.diffError });
  }

  return { update, destroy: () => changes.destroy() };
}

function ready(id) {
  const doc = docOf(id);
  if (card(id)?.worktree && !doc.diffAt) loadDiff(id).then(() => render());
  return changed(card(id), doc);
}

export const VIEWS = [
  { id: "activity", route: "task", title: () => t("Activity|view"), glyph: "lines", needs: "task", talks: true, ready: () => true, mount: mountSession },
  { id: "review", route: "review", title: () => t("Review|view"), glyph: "diff", needs: "task", stage: "review", ready, mount: mountDiff },
];

export const viewOf = (id) => VIEWS.find((view) => view.id === id) || null;

export function otherOf(look, id) {
  const now = viewOf(look);
  return VIEWS.find((view) => view !== now && view.needs === now?.needs && view.ready(id)) || null;
}
