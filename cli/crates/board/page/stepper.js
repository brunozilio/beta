import { h, icon } from "./dom.js";
import { glyph, working } from "./glyphs.js";
import { markdown } from "./md.js";
import { toggleMenu } from "./menu.js";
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

export function moreButton(groups) {
  const button = h(
    "button.icon-btn.task-more",
    {
      type: "button",
      "data-tip": t("Task actions"),
      "aria-label": t("Task actions"),
      "aria-haspopup": "menu",
      "aria-expanded": "false",
      onclick: () => toggleMenu({ anchor: button, label: t("Task actions"), groups: groups() }),
    },
    icon("more"),
  );
  return button;
}

function step(each, { picked, onPick }) {
  const inside = [h("span.step-i", {}, MARKS[each.state]()), h("span.step-name", {}, each.name)];
  if (!each.item) return h("li", {}, h(`div.step.${each.state}.still`, { title: each.name }, inside));
  const on = picked === each.item;
  return h("li", {}, h(`button.step.${each.state}${on ? ".on" : ""}`, { type: "button", title: each.name, "aria-current": on ? "step" : null, onclick: () => onPick(each.item) }, inside));
}

function brief(card) {
  const local = card.source === "local";
  return h(
    "div.stage-brief",
    {},
    h(
      "div.brief-head",
      {},
      icon(local ? "lines" : "issue"),
      h("span.brief-key", {}, card.key || t("Task")),
      card.jiraStatus ? h("span.brief-status", {}, card.jiraStatus) : null,
      card.link ? h("a.icon-btn.brief-link", { href: card.link, target: "_blank", rel: "noreferrer", "data-tip": t("Open issue"), "aria-label": t("Open issue") }, icon("external")) : null,
    ),
    h("p.brief-title", {}, card.title),
    card.description ? h("div.prose.brief-text", { html: markdown(card.description) }) : null,
  );
}

function sideOf(stage) {
  if (stage.when === "past") return glyph("check", 12);
  if (stage.side === "wait") return h("span.stage-wait", {}, glyph("wait", 14));
  return stage.side || null;
}

export function stagesPane(card, stages, { open, view, picked, onOpen, onPick }) {
  return stages.map((stage) => {
    const look = `section.stage-part.${stage.when}${stage.id === view ? ".in-view" : ""}`;
    const body = stage.id === "brief" ? brief(card) : stage.steps.length ? h("ol.steps", {}, stage.steps.map((each) => step(each, { picked, onPick }))) : null;
    if (!body) return h(look, {}, h("h2", {}, h("span.stage-head.still", {}, h("span.stage-name", {}, stage.name), h("span.stage-side", {}, sideOf(stage)))));
    const shown = open[stage.id] ?? stage.when === "now";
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
