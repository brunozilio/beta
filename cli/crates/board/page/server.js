import { h, replace } from "./dom.js";
import { crewPart } from "./crew.js";
import { toggle } from "./permissions.js";
import { broken, pageHead, repaint, savedMark, waitingLines } from "./setkit.js";
import { usagePart } from "./usage.js";
import { versionPart } from "./version.js";
import { t } from "./words.js";

function recovery({ api, ask, saved }) {
  const body = h("ul.set-list", {}, waitingLines(1));

  function paint(on) {
    repaint(body, () => replace(body, toggle({ id: "resume", name: t("Resume tasks by itself"), on }, change)));
  }

  async function change(on) {
    const told = await ask("PUT", "/api/server/restart", { resume: on });
    paint(told ? told.resume : !on);
    if (told) saved.say();
  }

  async function load() {
    const told = await api("GET", "/api/server").then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
    if (told.problem) return replace(body, broken(told.problem, load));
    paint(told.value.resume);
  }

  load();
  return h("section", { "aria-label": t("After a restart") }, h("h2.set-part", {}, t("After a restart")), body);
}

export function mountServer(box, ctx) {
  const saved = savedMark();
  const version = versionPart({ ...ctx, saved });
  const crew = crewPart({ ...ctx, saved });
  const usage = usagePart({ api: ctx.api });
  replace(box, pageHead(t("Server"), ctx.back, saved.element), version.element, crew.element, recovery({ ...ctx, saved }), usage.element);
  return {
    destroy: () => {
      crew.destroy();
      usage.destroy();
    },
    update: () => {
      version.update();
      crew.update();
    },
  };
}
