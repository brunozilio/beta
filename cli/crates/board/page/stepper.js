import { h, icon } from "./dom.js";
import { glyph, working } from "./glyphs.js";
import { stageMark } from "./stages.js";
import { t } from "./words.js";

const MARKS = { done: () => glyph("done"), need: () => glyph("wait"), work: () => working(), fail: () => glyph("fail"), todo: () => glyph("box") };

function hop(name, tip, keys, enabled, run) {
  return h("button.icon-btn.hop", { type: "button", disabled: !enabled, "data-tip": tip, "data-keys": keys, "aria-label": tip, onclick: run }, icon(name));
}

export function stageHop({ stages, at, reach, tone, onStep }) {
  const here = stages[at];
  return h(
    "span.hops.stage-hop",
    { role: "group", "aria-label": t("Stages") },
    hop("left", t("Previous stage"), "←", at > 0, () => onStep(-1)),
    h(
      `span.stage-at${tone === "need" || tone === "fail" ? `.${tone}` : ""}`,
      { "aria-live": "polite" },
      stageMark(here.id),
      h(
        "span.stage-names",
        {},
        stages.map((stage) => h(`span${stage.id === here.id ? ".on" : ""}`, { "aria-hidden": String(stage.id !== here.id) }, stage.name)),
      ),
    ),
    hop("right", t("Next stage"), "→", at < reach, () => onStep(1)),
  );
}

export function taskHop({ prev, next, onHop }) {
  return h("span.hops", { role: "group", "aria-label": t("Tasks") }, hop("up", t("Previous task"), "K", Boolean(prev), () => onHop(-1)), hop("down", t("Next task"), "J", Boolean(next), () => onHop(1)));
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
