import { h } from "./dom.js";
import { glyph } from "./glyphs.js";
import { logo } from "./logos.js";
import { modelLabel } from "./models.js";
import { stageMark } from "./stages.js";
import { t } from "./words.js";

const MARKS = { done: () => glyph("done"), need: () => glyph("wait"), work: () => h("i.step-live"), fail: () => glyph("fail"), todo: () => glyph("box"), listed: () => h("i.step-dot") };

const tipOf = (each) => ({ "data-side": "right", ...(each.title ? { "data-tip": each.title } : {}) });
const SAID = { done: () => t("Done"), work: () => t("Working"), need: () => t("Waiting|state"), fail: () => t("Failed|state") };
const TONES = { need: () => t("Waiting|state"), fail: () => t("Failed|state") };

export function stageSaid(name, tone) {
  const told = TONES[tone];
  return told ? `${name} · ${told()}` : name;
}

export function stageNow(stage, tone) {
  const label = stageSaid(stage.name, tone);
  return h(`span.stage-at${TONES[tone] ? `.${tone}` : ""}`, { role: "img", "aria-label": label, "data-tip": label }, stageMark(stage.mark || stage.id));
}

const done = (each) => each.state === "done";

function againButton({ model, why, asked }, onAgain) {
  const blocked = Boolean(why || asked);
  const tip = why || modelLabel(model);
  return h(
    "button.btn.step-again",
    { type: "button", "data-focus": "opinion:again", "aria-disabled": blocked ? "true" : null, "aria-description": tip, "data-tip": tip, "data-side": "right", onclick: () => !blocked && onAgain(model) },
    t("Try again"),
  );
}

export function stepRow(each, onStep, onAgain) {
  const read = each.reading && done(each);
  const said = read ? t("Reviewed") : SAID[each.state]?.();
  const inside = [
    h("span.step-i", said ? { role: "img", "aria-label": said } : {}, MARKS[each.state]()),
    each.brand && !each.again ? logo(each.brand, "step-logo") : null,
    h("span.step-name", each.again ? { "data-tip": each.name } : {}, each.name),
    each.side ? h("span.step-side", {}, each.side) : null,
    each.again ? againButton(each.again, onAgain) : null,
  ];
  const row = `li${done(each) ? ".done" : ""}${each.fill ? ".fill" : ""}`;
  if (!each.at) return h(row, {}, h(`div.step.${each.state}.still`, tipOf(each), inside));
  return h(row, {}, h(`button.step.${each.state}${each.on ? ".on" : ""}`, { type: "button", ...tipOf(each), "data-focus": each.key, "aria-current": each.on ? "step" : null, onclick: (event) => onStep(each.at, event) }, inside));
}

export function stagesPane(stages, { onStage, onStep, onAgain, beside = new Map() }) {
  return stages.map((stage) =>
    h(
      `section.stage-part.${stage.when}${stage.shown ? ".on" : ""}${TONES[stage.tone] ? `.${stage.tone}` : ""}${stage.fill ? ".fill" : ""}`,
      {},
      h(
        "div.stage-row",
        {},
        h(
          "h2",
          {},
          h(
            "button.stage-head",
            {
              type: "button",
              "data-focus": `stage:${stage.id}`,
              "aria-label": [stageSaid(stage.name, stage.tone), stage.when === "past" ? t("Done") : "", stage.side].filter(Boolean).join(", "),
              "aria-current": stage.shown ? "true" : null,
              "aria-disabled": stage.off ? "true" : null,
              onclick: (event) => stage.off || onStage(stage.id, event),
            },
            stageMark(stage.mark || stage.id),
            h("span.stage-name", {}, stage.name),
            stage.side ? h("span.stage-side", {}, stage.side) : null,
          ),
        ),
        beside.get(stage.id) || null,
      ),
      stage.shown && stage.steps.length ? h(`ol.steps${stage.grow ? ".grow" : ""}`, { "aria-label": stage.name }, stage.steps.map((each) => stepRow(each, onStep, onAgain))) : null,
    ),
  );
}
