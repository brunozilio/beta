import { brand } from "./brand.js";
import { nearLimit, shareOf } from "./setkit.js";
import { whenOf } from "./figures.js";
import { fullest } from "./providers.js";
import { t } from "./words.js";

const HUSHED = "board.hushed";
const KEPT = 50;

export function hushed(store = localStorage) {
  try {
    const told = JSON.parse(store.getItem(HUSHED) || "[]");
    return Array.isArray(told) ? told : [];
  } catch {
    return [];
  }
}

export function hush(id, store = localStorage) {
  store.setItem(HUSHED, JSON.stringify([...hushed(store).filter((each) => each !== id), id].slice(-KEPT)));
}

function mayConnect({ allowed, may }) {
  return Boolean(may.drive && (allowed.own ? allowed.providers : may.manage));
}

function solvable(account, now) {
  return now.may.manage || (account.from === "own" && mayConnect(now));
}

function limitOf(account) {
  const most = fullest(account.windows);
  if (!most || !nearLimit(most.used)) return null;
  const spent = shareOf(most.used) >= 100;
  const used = `${most.label}: ${shareOf(most.used)}%`;
  return {
    id: `limit:${account.id}:${most.id}:${most.resets || ""}`,
    page: "accounts",
    icon: "warn",
    name: spent ? t("{} reached its limit", account.label) : t("{} is near its limit", account.label),
    note: most.resets ? `${used} · ${t("Resets {}", whenOf(most.resets))}` : used,
    act: t("Connect another account"),
    does: "add",
  };
}

function accountTodos(accounts, now) {
  const connected = (accounts || []).filter((each) => each.connected);
  const broken = connected.filter((each) => each.error && solvable(each, now)).map((each) => ({ id: `broken:${each.id}`, page: "accounts", icon: "warn", name: t("{} needs attention", each.label), note: each.error, act: t("Connect again"), does: `again:${each.id}`, stays: true }));
  const limits = mayConnect(now) ? connected.map(limitOf).filter(Boolean) : [];
  const none = accounts && !connected.length && mayConnect(now);
  return [...broken, ...limits, ...(none ? [{ id: "none", page: "accounts", icon: "link", name: t("No AI connected"), note: "", act: t("Connect account"), does: "add", stays: true }] : [])];
}

function keyTodos(keys) {
  if (!keys || keys.owner || keys.why || !Array.isArray(keys.passkeys) || keys.passkeys.length) return [];
  return [{ id: "passkey", page: "profile", icon: "lock", name: t("Sign in without a password"), note: "", act: t("Create passkey"), does: "passkey" }];
}

function chromeTodos(chrome, now) {
  if (!now.may.drive || !chrome?.allowed || chrome.paused) return [];
  if (!chrome.browsers.length) return [{ id: "chrome", page: "browser", icon: "globe", name: t("Let {} test screens in Chrome", brand.title), note: "", act: t("Install"), does: "install" }];
  if (!chrome.browsers.some((each) => each.outdated)) return [];
  return [{ id: "chrome:old", page: "browser", icon: "globe", name: t("The Chrome extension has an update"), note: "", act: t("Update"), does: "update" }];
}

export function todosOf({ accounts, keys, chrome }, now, quiet = []) {
  const all = [...accountTodos(accounts?.accounts, now), ...keyTodos(keys), ...chromeTodos(chrome, now)];
  return all.filter((each) => each.stays || !quiet.includes(each.id));
}

export function todosNow(pulse, now) {
  const told = Object.fromEntries(["accounts", "keys", "chrome"].map((name) => [name, pulse.of(name).value]));
  return todosOf(told, now, hushed());
}

export function connectedOf(found) {
  const accounts = (found?.accounts || []).filter((each) => each.connected);
  return { ai: accounts, tools: found?.tools || [] };
}
