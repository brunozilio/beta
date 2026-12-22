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

const SOURCES = { keys, chrome, accounts: () => api("GET", "/api/accounts") };

export function createPulse() {
  const held = {};
  const heard = new Set();
  const asked = {};
  const wanted = () => (state.may.drive ? ["keys", "chrome", "accounts"] : ["keys"]);

  function keep(name, told) {
    held[name] = told;
    for (const hear of [...heard]) hear(name);
  }

  async function load(name) {
    const ticket = (asked[name] = (asked[name] || 0) + 1);
    const told = await SOURCES[name]().then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
    if (ticket === asked[name]) keep(name, told);
  }

  return {
    load,
    begin: () => wanted().forEach(load),
    of: (name) => held[name] || {},
    learn: (name, value) => {
      asked[name] = (asked[name] || 0) + 1;
      keep(name, { value });
    },
    settled: () => wanted().every((name) => held[name]),
    hear: (work) => (heard.add(work), () => heard.delete(work)),
  };
}
