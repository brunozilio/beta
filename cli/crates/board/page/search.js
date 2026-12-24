import { api } from "./app.js";

const PAUSE = 180;
const FEWEST = 2;

export function createSearch(changed) {
  let words = "";
  let found = [];
  let timer = 0;

  async function ask(wanted) {
    const told = await api("GET", `/api/search?words=${encodeURIComponent(wanted)}`).catch(() => null);
    if (wanted !== words) return;
    found = told?.found || [];
    changed();
  }

  return {
    of: (query) => (query.trim() === words ? found : []),
    look(query) {
      const wanted = query.trim();
      if (wanted === words) return;
      words = wanted;
      found = [];
      clearTimeout(timer);
      if (wanted.length >= FEWEST) timer = setTimeout(() => ask(wanted), PAUSE);
    },
    stop() {
      words = "";
      clearTimeout(timer);
    },
  };
}
