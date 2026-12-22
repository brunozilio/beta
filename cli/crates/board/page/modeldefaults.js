import { asked, busy, since } from "./connect.js";
import { OFF, TIERS } from "./modelgrid.js";

const TRIES = 60;
const PAUSE = 500;
const PARTS = [["model", ""], ["effort", "effort "]];

const NONE = "none";

export function defaultLines(now) {
  const { base, shared } = now;
  const moved = PARTS.filter(([part]) => now[part] && now[part] !== base[part]);
  const stays = moved.filter(([part]) => base[part] && !now.tiers?.execute?.[part] && !shared?.execute?.[part]).map(([part, word]) => `/model execute ${word}${base[part]}`);
  const main = moved.map(([part, word]) => `/model ${word}${now[part]}`);
  const tiers = TIERS.flatMap((tier) => PARTS.filter(([part]) => now.tiers?.[tier]?.[part]).map(([part, word]) => `/model ${tier} ${word}${now.tiers[tier][part] === OFF ? NONE : now.tiers[tier][part]}`));
  return [...stays, ...main, ...tiers];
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
