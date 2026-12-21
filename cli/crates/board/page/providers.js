import { h } from "./dom.js";
import { actionOf, sectionHead, stateOf } from "./connect.js";
import { figure, whenOf } from "./figures.js";
import { logo } from "./logos.js";
import { money, t } from "./words.js";

const ORDER = ["claude", "openai", "copilot", "antigravity", "grok", "kiro"];
const WEEK = "seven_day";

export function inOrder(accounts) {
  const at = (account) => {
    const found = ORDER.indexOf(account.id);
    return found < 0 ? ORDER.length : found;
  };
  return [...accounts].sort((one, two) => at(one) - at(two));
}

function shareOf(used) {
  return Math.round(Math.max(0, Math.min(100, Number(used) || 0)));
}

export function fullest(windows) {
  return (windows || []).reduce((most, each) => (!most || shareOf(each.used) > shareOf(most.used) ? each : most), null);
}

export function shownOf(windows) {
  const all = windows || [];
  const most = fullest(all);
  const week = all.find((each) => each.id === WEEK);
  const model = fullest(all.filter((each) => each.id?.startsWith(`${WEEK}_`)));
  if (!week || !model) return most ? [most] : [];
  return all.filter((each) => each === week || each === model || each === most);
}

function spentOf(account) {
  if (!account.calls) return t("Not used in 30 days");
  const spent = [
    account.cost === null ? "" : money(account.cost),
    account.credits === null ? "" : t("{} credits", figure(account.credits)),
    t("{} tokens", figure(account.input + account.output)),
  ].filter(Boolean);
  return t("30 days: {}", spent.join(" · "));
}

function windowLine(each) {
  const used = `${each.label}: ${shareOf(each.used)}%`;
  return each.resets ? `${used} · ${t("Resets {}", whenOf(each.resets))}` : used;
}

function bar(each) {
  const used = shareOf(each.used);
  return [
    h("span.set-bar", { role: "meter", "aria-label": each.label, "aria-valuemin": 0, "aria-valuemax": 100, "aria-valuenow": used }, h(`i${used >= 90 ? ".high" : ""}`, { style: { width: `${used}%` } })),
    h("span.set-share", {}, `${used}%`),
  ];
}

function usage(account) {
  const shown = shownOf(account.windows);
  const about = [...(account.windows || []).map(windowLine), spentOf(account)].join(" · ");
  const props = { "data-tip": about, "data-side": "top", tabindex: "0" };
  if (shown.length > 1) return h("span.set-usage.many", props, shown.map((each) => h("span.set-window", {}, h("span.set-of", {}, each.label), bar(each))));
  return h("span.set-usage", props, h("span.set-plan", {}, account.plan || ""), shown.map(bar));
}

function accountRow(account, rows) {
  const connect = (label) => rows.action(label, () => rows.begin(`/provider ${account.id}`, { title: t("Connect {}", account.label), mark: () => logo(account.id) }));
  const button = {
    connect: () => connect(t("Connect")),
    use: () => connect(t("Use mine")),
    disconnect: () => rows.disconnect(`provider:${account.id}`, `/provider ${account.id} off`),
    none: () => null,
  }[actionOf(account, rows.mine, rows.server || rows.allowed.providers)]();
  return h(
    `li.set-item${account.connected ? "" : ".off"}`,
    { "aria-label": account.label },
    h(
      "div.set-line",
      {},
      h("span.set-tile", {}, logo(account.id)),
      h("span.set-name", {}, account.label, account.connected ? rows.badge(account.from) : null),
      account.connected ? usage(account) : h("span.set-usage"),
      stateOf(account.connected),
      button,
    ),
    account.error ? h("p.set-problem", {}, account.error) : null,
  );
}

export function providersSection(found, rows) {
  const accounts = rows.allowed.providers || rows.server ? found.accounts : found.accounts.filter((each) => each.connected);
  const shown = inOrder(accounts);
  return h(
    "section.set-section",
    {},
    sectionHead(t("AI providers"), `${shown.filter((each) => each.connected).length}/${shown.length}`),
    shown.length ? h("ul.set-list", {}, shown.map((each) => accountRow(each, rows))) : h("div.set-empty", {}, t("None connected")),
  );
}
