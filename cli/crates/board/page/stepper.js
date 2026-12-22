import { h } from "./dom.js";
import { glyph, working } from "./glyphs.js";
import { stageMark } from "./stages.js";
import { t } from "./words.js";

const MARKS = { done: () => glyph("done"), need: () => glyph("wait"), work: () => working(), fail: () => glyph("fail"), todo: () => glyph("box") };

const TONES = { need: () => t("Waiting|state"), fail: () => t("Failed|state") };

export function stageNow(stage, tone) {
  const told = TONES[tone];
  const label = told ? `${stage.name} · ${told()}` : stage.name;
  return h(`span.stage-at${told ? `.${tone}` : ""}`, { role: "img", "aria-label": label, "data-tip": label }, stageMark(stage.id));
}

function step(each, { picked, onPick }) {
  const inside = [h("span.step-i", {}, MARKS[each.state]()), h("span.step-name", {}, each.name)];
  if (!each.item) return h("li", {}, h(`div.step.${each.state}.still`, { title: each.name }, inside));
  const on = picked === each.item;
  return h("li", {}, h(`button.step.${each.state}${on ? ".on" : ""}`, { type: "button", title: each.name, "aria-current": on ? "step" : null, onclick: () => onPick(each.item) }, inside));
}

function sideOf(stage) {
  if (stage.when === "past") return glyph("check", 12);
  return stage.side || null;
}

export function stagesPane(stages, { open, view, picked, onOpen, onPick }) {
  return stages.map((stage) => {
    const look = `section.stage-part.${stage.when}${stage.id === view ? ".in-view" : ""}`;
    const body = stage.steps.length ? h("ol.steps", {}, stage.steps.map((each) => step(each, { picked, onPick }))) : null;
    if (!body) return h(look, {}, h("h2", {}, h("span.stage-head.still", {}, h("span.stage-name", {}, stage.name), h("span.stage-side", {}, sideOf(stage)))));
    const shown = open[stage.id] ?? (stage.when === "now" || stage.id === view);
    const id = `stage-${stage.id}`;
    return h(
      look,
      {},
      h(
        "h2",
        {},
        h(
          "button.stage-head",
          { type: "button", "aria-expanded": String(shown), "aria-controls": id, onclick: () => onOpen(stage.id, !shown) },
          h("span.stage-name", {}, stage.name),
          h(`span.stage-caret${shown ? ".open" : ""}`, {}, glyph("chevron", 10)),
          h("span.stage-side", {}, sideOf(stage)),
        ),
      ),
      h("div.stage-fold", { id, hidden: !shown }, body),
    );
  });
}
