import { h } from "./dom.js";
import { glyph, working } from "./glyphs.js";
import { t } from "./words.js";

const STEPS = { commit: () => t("Commit"), push: () => t("Push"), create: () => t("Create PR") };
const NAMES = Object.keys(STEPS);

const said = (node, label) => (node.setAttribute("role", "img"), node.setAttribute("aria-label", label), node.removeAttribute("aria-hidden"), node);

const drawn = (at, now, broke) => {
  if (at < now) return ["ok", said(glyph("check"), t("Done|step"))];
  if (at > now) return ["", h("i.pl-dot")];
  return broke ? ["stop", said(glyph("fail"), t("Failed|state"))] : ["now", working()];
};

function listOf(name, broke) {
  const now = Math.max(0, NAMES.indexOf(name));
  const rows = NAMES.map((each, at) => {
    const [look, mark] = drawn(at, now, broke);
    return h(`li.pl-line${look ? `.${look}` : ""}`, { "aria-current": at === now ? "step" : null }, h("span.pl-i", {}, mark), h("span.pl-said", {}, STEPS[each]()));
  });
  return h("ol.pl-lines.pl-steps", { "aria-label": t("Opening…") }, rows);
}

export const openingSteps = (gate) => h("div", { role: "status" }, listOf(gate.step || gate.broke, false));

export const brokenSteps = (gate) => (gate.broke ? [listOf(gate.broke, true), h("p.pl-why", {}, gate.failed)] : null);
