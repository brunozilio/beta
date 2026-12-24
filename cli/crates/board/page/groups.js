import { viewOf } from "./cardview.js";
import { lineOf } from "./lanes.js";
import { settled } from "./stays.js";
import { t } from "./words.js";

const GROUPS = [
  { id: "need", name: () => t("Needs you"), holds: (_card, view) => view.needs },
  { id: "work", name: () => t("Working"), holds: (_card, view) => view.kind === "work" },
  { id: "line", name: () => t("In the queue"), holds: (_card, view) => view.kind === "line" },
  { id: "paused", name: () => t("Paused|group"), holds: (card) => !["review", "backlog", "done"].includes(card.column) },
  { id: "review", name: () => t("In review"), holds: (card) => card.column === "review" },
  { id: "drafts", name: () => t("Drafts"), holds: (card) => card.column === "backlog" },
  { id: "shipped", name: () => t("Shipped"), holds: (card) => card.column === "done" },
];

export function groupsOf(cards, who) {
  const placed = new Map(GROUPS.map((group) => [group, []]));
  for (const card of settled(cards)) {
    const view = viewOf(card, who);
    placed.get(GROUPS.find((group) => group.holds(card, view))).push(card);
  }
  return [...placed].filter(([, held]) => held.length).map(([group, held]) => ({ id: group.id, name: group.name(), cards: group.id === "line" ? lineOf(held) : held }));
}
