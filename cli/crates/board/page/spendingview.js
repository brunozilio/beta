import { figure } from "./figures.js";
import { brandName } from "./logos.js";
import { byMaker, makerMark, makerName, modelTitle } from "./makers.js";
import { fullest } from "./providers.js";
import { NONE } from "./spendingquery.js";
import { many, money, t } from "./words.js";

export const HUES = 3;
export const REST = "rest";
const UNKNOWN = "unknown";

export function accountOf(id) {
  const [from, provider, ...person] = String(id).split(":");
  return { from, provider: provider || NONE, person: person.join(":") };
}

function whose({ from, person }, { me, nameOf }) {
  if (from === "own") return person === me ? t("Only me") : nameOf(person);
  return from === UNKNOWN ? t("Not recorded") : t("Everyone");
}

export function accountName(id, all, who) {
  const account = accountOf(id);
  if (account.provider === NONE) return t("Account not recorded");
  const twins = all.filter((each) => accountOf(each).provider === account.provider);
  const name = brandName(account.provider);
  return twins.length > 1 ? `${name} · ${whose(account, who)}` : name;
}

export function costOf(sum) {
  if (typeof sum.cost === "number") return money(sum.cost);
  if (typeof sum.credits === "number") return t("{} credits", figure(sum.credits));
  return "";
}

export const tokensOf = (sum) => t("{} tokens", figure(sum.tokens));

export const shownCost = (sum) => costOf(sum) || tokensOf(sum);

export function perTask(told) {
  return told.priced && typeof told.tasked.cost === "number" ? money(told.tasked.cost / told.priced) : "–";
}

export function chartOf(told) {
  const priced = told.bars.some((bar) => Object.values(bar).some(([cost]) => cost !== null));
  const at = priced ? 0 : 1;
  const used = (id) => told.bars.some((bar) => bar[id]?.[at] > 0);
  const main = told.series.slice(0, HUES).filter(used);
  const others = told.series.slice(HUES).filter(used);
  const hue = (id) => told.series.indexOf(id);
  const sum = (bar, ids) => ids.reduce((total, id) => total + (bar[id]?.[at] || 0), 0);
  const parts = [...main.map((id) => ({ id, look: `hue-${hue(id)}`, ids: [id] })), ...(others.length ? [{ id: REST, look: "hue-rest", ids: others }] : [])];
  return { priced, parts, bars: told.bars.map((bar) => parts.map((part) => sum(bar, part.ids))) };
}

const STEPS = [1, 2, 2.5, 5, 10];

export function topOf(most) {
  if (!(most > 0)) return 1;
  const size = 10 ** Math.floor(Math.log10(most));
  return STEPS.find((step) => step * size >= most) * size;
}

export function planOf(id, { own, server, me }) {
  const { from, provider, person } = accountOf(id);
  const find = (all, fits) => (all || []).find((each) => each.id === provider && each.connected && fits(each));
  if (from === "own") return person === me ? find(own, (each) => each.from === "own") : null;
  return from === UNKNOWN ? null : find(server, () => true) || find(own, (each) => each.from !== "own") || null;
}

export function windowOf(plan) {
  return plan ? fullest(plan.windows) : null;
}

export function modelMenu(rows, on, pick) {
  return byMaker(rows).map(({ maker, rows: mine }) => ({
    label: makerName(maker),
    icon: makerMark(maker),
    items: mine.map((row) => ({ label: row.id === NONE ? t("Model not recorded") : modelTitle(row, rows), match: `${makerName(maker)} ${row.name}`, side: shownCost(row), on: row.id === on, run: () => pick(row.id) })),
  }));
}

export function unpricedSaid(sum) {
  return sum.unpriced ? many("{} call with no known price", "{} calls with no known price", sum.unpriced) : "";
}
