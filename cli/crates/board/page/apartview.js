import { jobOf } from "./apart.js";
import { api, card as cardOf } from "./app.js";
import { h } from "./dom.js";
import { quietSaid } from "./exits.js";
import { copyOf, createLog, headOf } from "./terminal.js";
import { within } from "./permitted.js";
import { t } from "./words.js";

export const partKey = (part) => (part ? `${part.kind}:${part.id}` : "");

function howEnded(job) {
  if (!job || job.state === "running") return "";
  if (job.quiet) return quietSaid(job) || t("Exit {}", 0);
  return job.state === "stopped" ? t("Stopped|state") : t("Exit {}", job.exit ?? 0);
}

export function endPart(id, part) {
  return api("DELETE", `/api/cards/${id}/${part.kind}`, { [part.kind]: part.id });
}

export function jobView(id, part, { onBack, onEnd }) {
  const card = cardOf(id);
  const job = jobOf(card, part.id);
  const name = within(job.command, card.worktree || card.repo || "").trim();
  const read = (from) => api("GET", `/api/cards/${id}/job?${new URLSearchParams({ job: part.id, ...(from === null ? {} : { from: String(from) }) })}`).catch(() => null);
  const log = createLog({ read });
  const head = headOf({ mark: "terminal", name, code: true, onBack, onEnd });
  head.add(copyOf(log));
  const element = h("section.apart-view", { "aria-label": job.name || name }, head.element, log.element);

  function update(now) {
    const found = jobOf(now, part.id);
    head.update(found && { ...found, running: found.state === "running" });
    log.ended(howEnded(found));
  }

  return { element, update, start: log.start, stop: log.stop, focus: () => log.element.focus({ preventScroll: true }) };
}
