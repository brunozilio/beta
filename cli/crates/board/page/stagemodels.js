import { h, replace } from "./dom.js";
import { brandOf, logo } from "./logos.js";
import { toggleMenu } from "./menu.js";
import { chosenFor, openGrid, saidOf, tierName } from "./modelgrid.js";
import { modelLabel } from "./models.js";

const ROLES = { plan: "main", build: "execute", review: "review" };

export function roleOf(stage, now) {
  const main = chosenFor(now, "main");
  const own = chosenFor(now, ROLES[stage]);
  const runs = { model: own.model || main.model, effort: own.effort || main.effort };
  if (stage !== "build") return { model: runs.model, beside: "", tip: `${tierName(ROLES[stage])}: ${saidOf(runs)}` };
  const beside = own.model && brandOf(own.model) !== brandOf(main.model) ? own.model : "";
  const helper = own.model || own.effort ? [`${tierName("execute")}: ${saidOf(runs)}`] : [];
  return { model: main.model, beside, tip: [`${tierName("main")}: ${saidOf(main)}`, ...helper].join(" · ") };
}

export function createStageModels({ now, may, choose }) {
  const made = new Map();

  function open(anchor, stage) {
    if (anchor.getAttribute("aria-expanded") === "true") return toggleMenu({ anchor });
    openGrid({ anchor, side: "auto", now, choose, tier: ROLES[stage] });
  }

  function make(stage, drives) {
    const node = drives
      ? h("button.stage-model", { type: "button", "data-focus": `model:${stage}`, "aria-haspopup": "dialog", "aria-expanded": "false", onclick: () => open(node, stage) })
      : h("span.stage-model");
    made.set(stage, { node, drives, drawn: "" });
    return made.get(stage);
  }

  function of(stage) {
    if (!ROLES[stage]) return null;
    const drives = may();
    const kept = made.get(stage)?.drives === drives ? made.get(stage) : make(stage, drives);
    const { model, beside, tip } = roleOf(stage, now());
    const drawn = [model, beside, tip].join("\n");
    if (drawn !== kept.drawn) {
      kept.drawn = drawn;
      kept.node.dataset.tip = tip;
      kept.node.setAttribute("aria-label", tip);
      if (!drives) kept.node.setAttribute("role", "img");
      replace(kept.node, logo(brandOf(model)), beside ? h("span.stage-beside", {}, logo(brandOf(beside))) : null, h("span.stage-model-name", {}, modelLabel(model)));
    }
    return kept.node;
  }

  return { of, key: () => String(may()) };
}
