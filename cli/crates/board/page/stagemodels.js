import { h, icon, replace } from "./dom.js";
import { brandOf, logo } from "./logos.js";
import { toggleMenu } from "./menu.js";
import { OFF, STAGES, chosenFor, openGrid, saidOf, tierName } from "./modelgrid.js";
import { modelLabel } from "./models.js";

export function roleOf(stage, now) {
  const [lead, helper] = STAGES[stage];
  const own = chosenFor(now, lead);
  if (own.model === OFF) return { model: "", tip: `${tierName(lead)}: ${saidOf(own)}` };
  const main = chosenFor(now, "main");
  const runs = { model: own.model || main.model, effort: own.effort || main.effort };
  const small = helper ? chosenFor(now, helper) : null;
  return { model: runs.model, tip: [[lead, runs], ...(small?.model ? [[helper, small]] : [])].map(([tier, each]) => `${tierName(tier)}: ${saidOf(each)}`).join(" · ") };
}

export function createStageModels({ now, may, choose }) {
  const made = new Map();

  function open(anchor, stage) {
    if (anchor.getAttribute("aria-expanded") === "true") return toggleMenu({ anchor });
    openGrid({ anchor, side: "auto", now, choose, stages: [stage] });
  }

  function make(stage, drives) {
    const node = drives
      ? h("button.stage-model", { type: "button", "data-focus": `model:${stage}`, "aria-haspopup": "dialog", "aria-expanded": "false", onclick: () => open(node, stage) })
      : h("span.stage-model");
    made.set(stage, { node, drives, drawn: "" });
    return made.get(stage);
  }

  function of(stage) {
    if (!STAGES[stage]) return null;
    const drives = may();
    const kept = made.get(stage)?.drives === drives ? made.get(stage) : make(stage, drives);
    const { model, tip } = roleOf(stage, now());
    const drawn = [model, tip].join("\n");
    if (drawn !== kept.drawn) {
      kept.drawn = drawn;
      kept.node.dataset.tip = tip;
      kept.node.setAttribute("aria-label", tip);
      if (!drives) kept.node.setAttribute("role", "img");
      replace(kept.node, ...(model ? [logo(brandOf(model)), h("span.stage-model-name", {}, modelLabel(model))] : [icon("person")]));
    }
    return kept.node;
  }

  return { of, key: () => String(may()) };
}
