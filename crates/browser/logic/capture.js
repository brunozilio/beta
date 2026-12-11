import { attach, send } from "./cdp.js";
import { catchResponse, forget } from "./intercept.js";
import { ok, refuse, sleep } from "./results.js";
import { loaded, newTab } from "./tabs.js";

const LONGEST = 900;

function renamer(renames) {
  const rules = renames.map((rule) => [String(rule.find), String(rule.replace)]);
  return `(() => {
  const rules = ${JSON.stringify(rules)}.map(([find, replace]) => [new RegExp(find, "gi"), replace]);
  const renamed = (node) => {
    if (node.nodeType === Node.TEXT_NODE) {
      let text = node.nodeValue;
      for (const [find, replace] of rules) text = text.replace(find, replace);
      if (text !== node.nodeValue) node.nodeValue = text;
      return;
    }
    for (const child of node.childNodes || []) renamed(child);
  };
  const start = () => {
    renamed(document.body || document.documentElement);
    new MutationObserver((changes) => changes.forEach((change) => {
      change.addedNodes.forEach(renamed);
      if (change.type === "characterData") renamed(change.target);
    })).observe(document.documentElement, { childList: true, subtree: true, characterData: true });
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start);
  else start();
})();`;
}

function checked(input) {
  const url = String(input.url || "").trim();
  if (!/^https:\/\//i.test(url)) refuse("`url` must be an https:// address.");
  const urlPattern = String(input.urlPattern || "").trim();
  if (!/^https:\/\//i.test(urlPattern)) refuse("`urlPattern` must be an https:// address, with * for any text.");
  const renames = Array.isArray(input.renames) ? input.renames : [];
  for (const rule of renames) {
    try {
      new RegExp(String(rule?.find), "gi");
    } catch (error) {
      refuse(`\`${rule?.find}\` is not a valid regular expression: ${error.message}`);
    }
  }
  const seconds = Math.min(Math.max(Number(input.seconds) || LONGEST, 1), LONGEST);
  return { url, urlPattern, renames, seconds };
}

export async function capture(session, input) {
  const { url, urlPattern, renames, seconds } = checked(input);
  const tab = await loaded((await newTab(session, "about:blank")).id);
  await attach(tab.id);
  const caught = catchResponse(tab.id, urlPattern);
  if (renames.length > 0) {
    await send(tab.id, "Page.enable");
    await send(tab.id, "Page.addScriptToEvaluateOnNewDocument", { source: renamer(renames) });
  }
  await chrome.tabs.update(tab.id, { url, active: true });
  const body = await Promise.race([caught, sleep(seconds * 1000).then(() => null)]);
  if (body === null) {
    await forget(tab.id);
    refuse("Nothing arrived from the page in time; connect again and finish in the browser.");
  }
  return ok(body);
}
