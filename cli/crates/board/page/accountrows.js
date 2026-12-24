import { h, icon } from "./dom.js";
import { inOf, whenOf } from "./figures.js";
import { logo, markOf, plug } from "./logos.js";
import { fullest, spentOf } from "./providers.js";
import { meter, nearLimit, shareOf } from "./setkit.js";
import { many, t } from "./words.js";

export function markFor(each) {
  if (each.kind === "ai") return logo(each.id);
  if (each.id === "github") return icon("github");
  if (each.service) return markOf(each.service);
  return each.kind === "mcp" || each.tool?.kind === "mcp" ? plug() : icon("code");
}

function noteOf(row) {
  if (row.kind === "hub") return { text: row.hub.pending && !row.hub.pending.problem ? t("Waiting for approval") : row.hub.login || "" };
  if (row.kind === "tool") return { text: row.tool.address || "" };
  if (row.account.reading) return { text: t("Loading…") };
  if (row.account.error) return { text: row.account.error, look: ".bad" };
  const most = fullest(row.account.windows);
  if (most && nearLimit(most.used)) return { text: `${most.label}: ${shareOf(most.used)}%`, look: ".hot" };
  return { text: row.account.plan || "" };
}

export function accountRow(row, on, open, owns, whose = [row.who]) {
  const note = noteOf(row);
  const most = row.kind === "ai" ? fullest(row.account.windows) : null;
  return h(
    "button.set-line.set-open",
    { type: "button", "aria-expanded": String(on), "data-keep": row.key, onclick: open },
    h("span.set-tile", {}, markFor(row)),
    h("span.set-two", {}, h("strong", {}, row.name), note.text ? h(`small${note.look || ""}`, {}, note.text) : null),
    most && !on ? meter(most.used, "i.set-meter.small") : null,
    owns ? h("span.set-who", {}, whose.map((who) => (who === "own" ? t("Only me") : t("Everyone"))).join(" · ")) : null,
    icon("down"),
  );
}

function windowRow(each) {
  return h("div.set-use.whole", {}, h("span", {}, each.label, each.resets ? h("small", { "data-tip": whenOf(each.resets), "data-side": "top" }, t("Resets {}|soon", inOf(each.resets))) : null), meter(each.used), h("em", {}, `${shareOf(each.used)}%`));
}

function doing(row, can, does) {
  const button = (name, label, look = "") => (can[name] ? h(`button.btn${look}`, { type: "button", "data-keep": `${row.key}:${name}`, disabled: does.busy, onclick: does[name] }, label) : null);
  const off = can.off ? button("off", does.sure ? t("Confirm") : t("Disconnect"), does.sure ? ".sure" : ".ghost") : null;
  const all = [button("again", t("Connect again")), button("use", t("Use mine")), button("share", t("Connect for everyone")), off];
  const uses = does.sure && does.uses ? h("p.set-quiet", { role: "status" }, many("{} open task uses it", "{} open tasks use it", does.uses)) : null;
  return all.some(Boolean) ? [uses, h("div.set-doing", {}, all)] : null;
}

function signing(pending, does) {
  if (pending.problem) return [h("p.set-problem", { role: "alert" }, pending.problem), h("div.set-doing", {}, h("button.btn", { type: "button", onclick: does.retry }, t("Connect again")))];
  return [
    h("div.set-doing", {}, h("a.btn.solid", { href: pending.url, target: "_blank", rel: "noreferrer" }, t("Open the sign-in page"), icon("external")), pending.code ? h("code.acc-code", {}, pending.code) : null, h("button.btn.ghost", { type: "button", "data-keep": "hub:cancel", onclick: does.cancel }, t("Cancel"))),
  ];
}

function summed(account) {
  if (account.reading) return t("Loading…");
  return [account.plan, account.calls === undefined ? "" : spentOf(account)].filter(Boolean).join(" · ");
}

export function accountDetail(row, can, does) {
  if (row.hub?.pending) return h("div.set-detail", {}, signing(row.hub.pending, does));
  const account = row.account;
  return h("div.set-detail", {}, account ? [(account.windows || []).map(windowRow), h("p.set-quiet", {}, summed(account))] : null, row.hub?.author ? does.author : null, doing(row, can, does));
}
