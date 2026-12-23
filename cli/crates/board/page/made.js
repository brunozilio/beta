import { t } from "./words.js";

const KINDS = new Set(["image", "video", "document"]);
const REACH = { backlog: 0, planning: 1, working: 1, review: 2, done: 3 };
const STAGES = [
  { id: "brief", name: () => t("Brief") },
  { id: "build", name: () => t("Creation") },
  { id: "review", name: () => t("Approval") },
  { id: "shipped", name: () => t("Deliver") },
];

export const made = (card) => (KINDS.has(card?.making) ? card.making : "");

export const roundsOf = (card) => (made(card) && Array.isArray(card.pieces) ? card.pieces.filter((round) => round?.files?.length) : []);

export const approvable = (card) => card?.column === "review" && card.state === "idle" && roundsOf(card).length > 0;

export function awaited(card) {
  if (!made(card) || card.state !== "idle") return "";
  if (approvable(card)) return "approve";
  return card.column === "working" && card.items.some((item) => item.kind === "result") ? "answer" : "";
}

export const madeReach = (card) => REACH[card.column] ?? 0;

export function madeStages(card) {
  const reach = madeReach(card);
  return STAGES.map(({ id, name }, index) => ({ id, mark: id, name: name(), when: index < reach || (index === reach && id === "shipped") ? "past" : index === reach ? "now" : "next", steps: [], side: "" }));
}

export function madeAnchors(card) {
  const from = roundsOf(card)[0];
  const shown = from ? card.items.find((item) => item.kind === "result" && Number(item.at) >= Number(from.at) - 60000) : null;
  const first = card.items.find((item) => item.kind !== "note");
  return { brief: "brief", build: first?.id || null, review: shown?.id || null, shipped: null };
}
