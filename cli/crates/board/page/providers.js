import { figure } from "./figures.js";
import { shareOf } from "./setkit.js";
import { money, t } from "./words.js";

const ORDER = ["claude", "openai", "copilot", "antigravity", "grok", "kiro"];
const WEEK = "seven_day";
const MODEL = `${WEEK}_`;

export function inOrder(accounts) {
  const at = (account) => {
    const found = ORDER.indexOf(account.id);
    return found < 0 ? ORDER.length : found;
  };
  return [...accounts].sort((one, two) => at(one) - at(two));
}

export function fullest(windows) {
  return (windows || []).reduce((most, each) => (!most || shareOf(each.used) > shareOf(most.used) ? each : most), null);
}

export function shownOf(windows) {
  const all = windows || [];
  const most = fullest(all);
  const week = all.find((each) => each.id === WEEK);
  const model = fullest(all.filter((each) => each.id?.startsWith(MODEL)));
  if (!week || !model) return most ? [most] : [];
  return all.filter((each) => each === week || each === model || each === most);
}

export function shortOf(each) {
  const [period, inside] = each.label.split(" (");
  return inside && each.id?.startsWith(MODEL) ? inside.replace(")", "") : period;
}

export function spentOf(account) {
  if (!account.calls) return t("Not used in 30 days");
  const spent = [
    account.cost === null ? "" : money(account.cost),
    account.credits === null ? "" : t("{} credits", figure(account.credits)),
    t("{} tokens", figure(account.input + account.output)),
  ].filter(Boolean);
  return t("30 days: {}", spent.join(" · "));
}
