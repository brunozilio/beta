import { fullest } from "./providers.js";
import { nearLimit } from "./setkit.js";

function troubled(accounts) {
  const connected = (accounts || []).filter((each) => each.connected);
  const near = (each) => nearLimit(fullest(each.windows)?.used);
  return Boolean(accounts) && (!connected.length || connected.some((each) => each.error || near(each)));
}

export function needing({ accounts, chrome }, may) {
  const old = may.drive && chrome?.allowed && !chrome.paused && chrome.browsers.some((each) => each.outdated);
  return [may.manage && troubled(accounts?.accounts) ? "accounts" : "", old ? "browser" : ""].filter(Boolean);
}
