import { mountReview } from "./review.js";
import { mountSession } from "./session.js";
import { t } from "./words.js";

export const VIEWS = [
  { id: "activity", route: "task", title: () => t("Conversation"), glyph: "lines", mount: mountSession },
  { id: "review", route: "review", title: () => t("Review"), glyph: "diff", mount: mountReview },
];

export const viewOf = (id) => VIEWS.find((view) => view.id === id) || VIEWS[0];
