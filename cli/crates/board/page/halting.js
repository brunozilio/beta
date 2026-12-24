import { api, attempt, card as cardOf, toast } from "./app.js";
import { h } from "./dom.js";
import { retry } from "./inboxitem.js";
import { queued } from "./lanes.js";
import { t } from "./words.js";

const AGAIN = 2200;
let armed = null;

function disarm() {
  if (!armed) return;
  clearTimeout(armed.timer);
  armed.hint.remove();
  armed = null;
}

export async function stopTask(id) {
  disarm();
  const waited = queued(cardOf(id));
  if (!(await attempt(() => api("POST", `/api/cards/${id}/stop`, {})))) return false;
  const back = { label: waited ? t("Put back") : t("Resume"), run: () => cardOf(id) && retry({ card: cardOf(id) }) };
  toast(waited ? t("Taken out of the queue") : t("Agent stopped"), { action: back });
  return true;
}

export function escStop(id) {
  if (armed?.id === id) return stopTask(id);
  disarm();
  const text = queued(cardOf(id)) ? t("Esc again to leave the queue") : t("Esc again to stop");
  const hint = h("div.dock-hint", { role: "status" }, text);
  (document.querySelector(".dock") || document.body).append(hint);
  armed = { id, hint, timer: setTimeout(disarm, AGAIN) };
}
