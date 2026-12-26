import { api, attempt, render, toast } from "./app.js";
import { toggleMenu } from "./menu.js";
import { goes } from "./pulls.js";
import { METHODS } from "./reviewfiles.js";
import { t } from "./words.js";

const KEPT = "board.review.method";
const SHORT = { merge: () => t("Merge"), squash: () => t("Squash"), rebase: () => t("Rebase") };
const LABELS = { merge: () => t("Merge commit"), squash: () => t("Squash and merge"), rebase: () => t("Rebase and merge") };

function chosen() {
  const kept = localStorage.getItem(KEPT);
  return METHODS.includes(kept) ? kept : "merge";
}

export const methodNow = () => ({ short: SHORT[chosen()](), long: LABELS[chosen()]() });

export function chooseMethod(anchor, repaint) {
  return toggleMenu({
    anchor,
    label: t("Merge method"),
    side: "top-end",
    groups: [{ items: METHODS.map((each) => ({ label: LABELS[each](), on: each === chosen(), run: () => (localStorage.setItem(KEPT, each), repaint()) })) }],
  });
}

export async function mergePulls(id) {
  const done = await attempt(() => api("POST", `/api/cards/${id}/merge`, { method: chosen() }));
  if (done) toast(t("Pull request #{} merged", done.pull?.number ?? ""));
  return done;
}

export async function closePulls(id) {
  const done = await attempt(() => api("POST", `/api/cards/${id}/close`));
  if (done) toast(t("Pull request #{} closed", done.pull?.number ?? ""));
  return done;
}

export async function opening(id, work) {
  goes(id, true);
  render();
  try {
    return await work();
  } finally {
    goes(id, false);
    render();
  }
}

export async function openPull(id) {
  const done = await opening(id, () => attempt(() => api("POST", `/api/cards/${id}/deliver`)));
  if (done?.pull) toast(t("Pull request #{} opened", done.pull.number));
  return done;
}

export function askFix(id, what) {
  return attempt(() => api("POST", `/api/cards/${id}/fix`, { what }));
}
