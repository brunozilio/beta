import { api, attempt, state, toast } from "./app.js";
import { h, icon } from "./dom.js";
import { t } from "./words.js";

export async function pauseQueue(on) {
  const told = await attempt(() => api("PUT", "/api/server/queue", { paused: on }));
  if (told) state.lanes = told.lanes;
  return Boolean(told);
}

export async function toFront(id) {
  if (await attempt(() => api("POST", `/api/cards/${id}/front`, {}))) toast(t("Moved to the front of the queue"));
}

export async function outOfLine(id) {
  if (await attempt(() => api("POST", `/api/cards/${id}/stop`, {}))) toast(t("Taken out of the queue"));
}

export function pauseButton(tag, done) {
  const paused = Boolean(state.lanes?.paused);
  const change = async () => {
    if (await pauseQueue(!paused)) done();
  };
  return h(tag, { type: "button", "aria-label": paused ? t("Resume the queue") : t("Pause the queue"), "data-keep": "pause", onclick: change }, icon(paused ? "play" : "pause"), paused ? t("Resume") : t("Pause"));
}
