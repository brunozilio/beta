import { h, icon } from "./dom.js";
import { logo, markOf, plug } from "./logos.js";
import { toggleMenu } from "./menu.js";
import { fullest } from "./providers.js";
import { meter, nearLimit, shareOf } from "./setkit.js";
import { many, t } from "./words.js";

export function markFor(each) {
  if (each.kind === "ai") return logo(each.id);
  if (each.id === "github") return icon("github");
  if (each.service) return markOf(each.service);
  return each.kind === "mcp" || each.tool?.kind === "mcp" ? plug() : icon("code");
}

export function menuOf(row, can, does) {
  const uses = does.uses ? many("{} open task uses it", "{} open tasks use it", does.uses) : "";
  return [
    can.again && { label: t("Connect again"), run: does.again },
    can.use && { label: t("Use mine"), run: does.use },
    can.more && { label: t("Ask to create and edit"), run: does.more },
    can.share && { label: t("Connect for everyone"), run: does.share },
    can.author && { label: t("Commit author"), run: does.author },
    can.off && { label: t("Disconnect"), note: uses, sure: t("Confirm"), run: does.off },
  ].filter(Boolean);
}

function used(windows) {
  const most = fullest(windows);
  if (!most) return null;
  return h("div.acc-used", {}, h(`span${nearLimit(most.used) ? ".hot" : ""}`, {}, most.label), meter(most.used), h("em", {}, `${shareOf(most.used)}%`));
}

function more(row, groups) {
  const filled = groups.filter((group) => group.items.length);
  if (!filled.length) return h("i.acc-gap");
  const button = h("button.icon-btn", { type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", "aria-label": `${t("Actions")}: ${row.name}`, "data-keep": row.key }, icon("more"));
  button.addEventListener("click", () => toggleMenu({ anchor: button, label: t("Actions"), title: row.name, side: "bottom-end", groups: filled }));
  return button;
}

export function accountRow(group, groups) {
  const [row] = group;
  const own = group.some((each) => each.who === "own" && each.kind !== "ai");
  const bad = row.account?.error || "";
  return h(
    "div.set-line",
    {},
    h("span.set-tile", {}, markFor(row)),
    h("span.set-two", {}, h("strong", {}, row.name, own ? h("span.set-badge", {}, t("Only me")) : null), bad ? h("small.bad", {}, bad) : null),
    row.account && !bad ? used(row.account.windows) : null,
    more(row, groups),
  );
}

export function signing(pending, does) {
  if (pending.problem) return h("div.set-detail", {}, h("p.set-problem", { role: "alert" }, pending.problem), h("div.set-doing", {}, h("button.btn", { type: "button", onclick: does.retry }, t("Connect again"))));
  return h(
    "div.set-detail",
    {},
    h("div.set-doing", {}, h("a.btn.solid", { href: pending.url, target: "_blank", rel: "noreferrer" }, t("Open the sign-in page"), icon("external")), pending.code ? h("code.acc-code", {}, pending.code) : null, h("button.btn.ghost", { type: "button", "data-keep": "hub:cancel", onclick: does.cancel }, t("Cancel"))),
  );
}
