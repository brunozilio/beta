import { shareOf } from "./setkit.js";

const ORDER = ["claude", "openai", "copilot", "antigravity", "grok", "kiro"];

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
