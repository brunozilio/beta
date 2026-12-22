import { h } from "./dom.js";
import { mark } from "./taskmarks.js";
import { many, money, t } from "./words.js";

export function lasted(ms) {
  const seconds = Math.round(Math.max(0, Number(ms) || 0) / 1000);
  if (seconds < 60) return t("{} s", seconds);
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return t("{} min", minutes);
  return t("{}h {}m", Math.floor(minutes / 60), String(minutes % 60).padStart(2, "0"));
}

export function tokens(count) {
  const whole = Math.max(0, Math.round(Number(count) || 0));
  if (whole < 1000) return String(whole);
  if (whole < 999500) return `${Math.round(whole / 1000)}k`;
  return `${(whole / 1e6).toFixed(1)}M`;
}

function checked(card) {
  const pull = card.pull;
  const total = Number(pull?.checksTotal) || 0;
  if (pull?.state !== "OPEN" || !total) return null;
  const passed = Number(pull.checksPassed) || 0;
  const tone = passed === total ? "ok" : pull.checks === "failing" ? "bad" : "";
  return { icon: "flask", label: t("Checks"), value: `${passed}/${total}`, tone };
}

export function testsSaid(tests) {
  const failed = Number(tests?.failed) || 0;
  const passed = Number(tests?.passed) || 0;
  if (failed) return { text: many("{} failed", "{} failed", failed), tone: "bad" };
  return { text: many("{} passed", "{} passed", passed), tone: "ok" };
}

function tested(card) {
  if (!card.tests) return null;
  const said = testsSaid(card.tests);
  return { icon: "flask", label: t("Tests"), value: said.text, tone: said.tone, tip: card.tests.command || "" };
}

export function summaryRows(card) {
  const spent = card?.spent || {};
  const rows = [card ? checked(card) || tested(card) : null];
  if (Number(spent.worked) > 0) rows.push({ icon: "clock", label: t("Time"), value: lasted(spent.worked) });
  const used = (Number(spent.input) || 0) + (Number(spent.output) || 0);
  if (used > 0) rows.push({ icon: "token", label: t("Tokens"), value: tokens(used), tip: t("{} in, {} out", tokens(spent.input), tokens(spent.output)) });
  return rows.filter(Boolean);
}

export function summaryCard(card, more = []) {
  const rows = [...summaryRows(card), ...more];
  const cost = Number(card?.spent?.cost) || 0;
  if (!rows.length && !cost) return null;
  const line = (row) =>
    h(
      "div.sum-row",
      { "data-tip": row.tip || null, "data-side": row.tip ? "top" : null },
      h("dt", {}, row.icon ? mark(row.icon) : null, row.label),
      h(`dd${row.tone ? `.${row.tone}` : ""}`, {}, row.value),
    );
  const total = cost ? h("div.sum-row.sum-total", {}, h("dt", {}, t("Cost")), h("dd", {}, money(cost))) : null;
  return h("dl.sum", { "aria-label": t("Summary") }, rows.map(line), total);
}
