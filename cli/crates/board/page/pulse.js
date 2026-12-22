import { missing } from "/own/passkey.js";
import { api, state } from "./app.js";
import { language, spoke } from "./words.js";

const OFF = { allowed: false, browsers: [] };

async function keys() {
  const [account, answer] = await Promise.all([api("GET", "/api/account"), fetch(`/api/me?language=${encodeURIComponent(language())}`)]);
  const me = await answer.json();
  return { passkeys: account.passkeys, me, owner: state.role === "owner", why: missing(me) };
}

async function chrome() {
  const answer = await fetch(spoke("/api/browser"));
  if (answer.status === 404) return OFF;
  if (!answer.ok) throw new Error((await answer.json().catch(() => ({}))).error);
  return answer.json();
}

const SOURCES = { keys, chrome };

const told = (asking) => asking.then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));

function unread(found) {
  return { ...found, accounts: (found.accounts || []).map(({ reading, ...each }) => each) };
}

export async function accountsIn(asks, known, show) {
  const ask = (...more) => told(api("GET", `/api/accounts${[...asks, ...more].map((each, at) => (at ? "&" : "?") + each).join("")}`));
  let over = false;
  const listed = known ? null : ask("listed=1").then(({ value }) => (value && !over && show(value), value));
  const whole = await ask();
  over = true;
  if (!whole.problem) return whole;
  const early = await listed;
  const value = known || (early && unread(early));
  return value ? { value, problem: whole.problem } : whole;
}

export function createPulse() {
  const held = {};
  const heard = new Set();
  const asked = {};
  const wanted = () => (state.may.drive ? ["keys", "chrome", "accounts"] : ["keys"]);

  function keep(name, found) {
    held[name] = found;
    for (const hear of [...heard]) hear(name);
  }

  function accounts(last) {
    const { value, partial } = held.accounts || {};
    return accountsIn([], partial ? null : value, (listed) => last() && keep("accounts", { value: listed, partial: true }));
  }

  async function load(name) {
    const ticket = (asked[name] = (asked[name] || 0) + 1);
    const last = () => ticket === asked[name];
    const found = await (name === "accounts" ? accounts(last) : told(SOURCES[name]()));
    if (last()) keep(name, found);
  }

  return {
    load,
    begin: () => wanted().forEach(load),
    of: (name) => held[name] || {},
    learn: (name, value) => {
      asked[name] = (asked[name] || 0) + 1;
      keep(name, { value });
    },
    settled: () => wanted().every((name) => held[name] && !held[name].partial),
    hear: (work) => (heard.add(work), () => heard.delete(work)),
  };
}
