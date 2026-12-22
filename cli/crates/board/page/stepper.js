import { h } from "./dom.js";
import { glyph, working } from "./glyphs.js";
import { stageMark } from "./stages.js";
import { t } from "./words.js";

const MARKS = { done: () => glyph("done"), need: () => glyph("wait"), work: () => working(), fail: () => glyph("fail"), todo: () => glyph("box") };

const tipOf = (each) => ({ "data-side": "right", ...(each.title ? { "data-tip": each.title } : { "data-whole": ".step-name" }) });
const TONES = { need: () => t("Waiting|state"), fail: () => t("Failed|state") };

export function stageSaid(name, tone) {
  const told = TONES[tone];
  return told ? `${name} · ${told()}` : name;
}

export function stageNow(stage, tone) {
  const label = stageSaid(stage.name, tone);
  return h(`span.stage-at${TONES[tone] ? `.${tone}` : ""}`, { role: "img", "aria-label": label, "data-tip": label }, stageMark(stage.mark || stage.id));
}

export function stepRow(each, onStep) {
  const done = each.reading && each.state === "done";
  const inside = [
    h("span.step-i", done ? { role: "img", "aria-label": t("Reviewed") } : {}, MARKS[each.state]()),
    h("span.step-name", {}, each.name),
    each.side ? h("span.step-side", {}, each.side) : null,
  ];
  if (!each.at) return h("li", {}, h(`div.step.${each.state}.still`, tipOf(each), inside));
  return h("li", {}, h(`button.step.${each.state}${each.on ? ".on" : ""}`, { type: "button", ...tipOf(each), "data-focus": each.key, "aria-current": each.on ? "step" : null, onclick: (event) => onStep(each.at, event) }, inside));
}

export function stagesPane(stages, { onStage, onStep }) {
  return stages.map((stage) =>
    h(
      `section.stage-part.${stage.when}${stage.shown ? ".on" : ""}${TONES[stage.tone] ? `.${stage.tone}` : ""}`,
      {},
      h(
        "h2",
        {},
        h(
          "button.stage-head",
          {
            type: "button",
            "data-focus": `stage:${stage.id}`,
            "aria-label": [stageSaid(stage.name, stage.tone), stage.side].filter(Boolean).join(", "),
            "aria-current": stage.shown ? "true" : null,
            "aria-disabled": stage.off ? "true" : null,
            onclick: (event) => stage.off || onStage(stage.id, event),
          },
          stageMark(stage.mark || stage.id),
          h("span.stage-name", {}, stage.name),
          stage.side ? h("span.stage-side", {}, stage.side) : null,
        ),
      ),
      stage.shown && stage.steps.length ? h("ol.steps", { "aria-label": stage.name }, stage.steps.map((each) => stepRow(each, onStep))) : null,
    ),
  );
}
