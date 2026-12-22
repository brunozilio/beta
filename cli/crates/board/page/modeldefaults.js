import { asked, busy, since } from "./connect.js";
import { TIERS } from "./modelgrid.js";

const TRIES = 60;
const PAUSE = 500;
const PARTS = [["model", ""], ["effort", "effort "]];

export function defaultLines(now, base) {
  const main = PARTS.filter(([part]) => now[part] && now[part] !== base[part]).map(([part, word]) => `/model ${word}${now[part]}`);
  const tiers = TIERS.flatMap((tier) => PARTS.filter(([part]) => now.tiers?.[tier]?.[part]).map(([part, word]) => `/model ${tier} ${word}${now.tiers[tier][part]}`));
  return [...main, ...tiers];
}

export function clearLines(tier) {
  return PARTS.map(([, word]) => `/model ${tier} ${word}off`);
}

export function mayDefault(allowed, may) {
  return Boolean(may.drive && (allowed.own ? allowed.providers : may.manage));
}

export async function runLines(lines, { root, card, learned, api, pause = (time) => new Promise((done) => setTimeout(done, time)) }) {
  for (const text of lines) {
    const before = learned ? 0 : asked(card(), text);
    const sent = await api("POST", root, { text });
    learned?.(sent);
    let said = [];
    for (let step = 0; step < TRIES; step++) {
      await pause(PAUSE);
      said = since(card(), text, before);
      if (!busy(card()) && (said.length || learned)) break;
    }
    const wrong = said.find((item) => item.kind === "error");
    if (wrong) throw new Error(wrong.text);
  }
}
