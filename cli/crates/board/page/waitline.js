import { api, attempt, state, toast } from "./app.js";
import { h, icon } from "./dom.js";
import { pausedIn } from "./lanes.js";
import { t } from "./words.js";

export async function pauseQueue(lane, on) {
  const told = await attempt(() => api("PUT", "/api/server/queue", { lane, paused: on }));
  if (told) state.lanes = told.lanes;
  return Boolean(told);
}

export async function toFront(id) {
  if (await attempt(() => api("POST", `/api/cards/${id}/front`, {}))) toast(t("Moved to the front of the queue"));
}

export function pauseButton(tag, { id, name }, done) {
  const paused = pausedIn(state.lanes, id) === "hand";
  const label = `${name()}: ${paused ? t("Resume the queue") : t("Pause the queue")}`;
  const change = async () => {
    if (await pauseQueue(id, !paused)) done();
  };
  return h(tag, { type: "button", "aria-label": label, "data-keep": `pause:${id}`, onclick: change }, icon(paused ? "play" : "pause"), paused ? t("Resume") : t("Pause"));
}
