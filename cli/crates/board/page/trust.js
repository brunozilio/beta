import { h } from "./dom.js";
import { around, t } from "./words.js";

export function offerOf(ask, me, may) {
  if (!may.drive || !me || ask?.ask !== "permission" || ask.status !== "pending" || ask.reason || !ask.always) return null;
  const own = (ask.trusted?.by || []).find((each) => each.id === me);
  return own && ask.trusted.action ? { action: ask.trusted.action, times: own.times } : null;
}

export function offerLine(offer, { squad, whole, busy, choose }) {
  if (!offer) return null;
  return h(
    "aside.trust",
    { "aria-label": t("Always accept") },
    h("div.trust-said", {}, h("p", {}, around("You accepted {} {} times", h("code", {}, offer.action), String(offer.times))), h("small", {}, whole ? t("For every task in {}", squad) : t("Only for your tasks in {}", squad))),
    h("button.btn", { type: "button", disabled: Boolean(busy), "aria-busy": String(busy === "rule"), onclick: () => choose("rule") }, t("Always accept")),
  );
}
