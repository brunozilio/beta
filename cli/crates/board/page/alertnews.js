const KEPT = "board.alerts";
const USUAL = { turn: true, fail: true, done: false, notify: false, sound: false, count: true };

export function readAlerts(store = localStorage) {
  let kept = null;
  try {
    kept = JSON.parse(store.getItem(KEPT) || "null");
  } catch {
    kept = null;
  }
  return Object.fromEntries(Object.entries(USUAL).map(([name, usual]) => [name, typeof kept?.[name] === "boolean" ? kept[name] : usual]));
}

export function keepAlert(name, on, store = localStorage) {
  store.setItem(KEPT, JSON.stringify({ ...readAlerts(store), [name]: on }));
}

export const countOn = (wanted, waits) => wanted.count && waits > 0;

export function asked(scope = globalThis) {
  return typeof scope.Notification === "function" ? scope.Notification.permission : "none";
}

export function newsOf(before, { items, cards, me }) {
  const seen = { keys: new Set([...(before?.keys || []), ...items.map((item) => item.key)]), done: new Set(cards.filter((card) => card.column === "done").map((card) => card.id)), cards: new Set(cards.map((card) => card.id)) };
  if (!before) return { news: [], seen };
  const waits = items.filter((item) => !before.keys.has(item.key)).map((item) => ({ kind: item.kind === "failed" ? "fail" : "turn", key: item.key, card: item.card, item }));
  const mine = (card) => !card.owner?.id || card.owner.id === me;
  const over = cards.filter((card) => card.column === "done" && before.cards.has(card.id) && !before.done.has(card.id) && mine(card));
  return { news: [...waits, ...over.map((card) => ({ kind: "done", key: `${card.id}:done`, card, item: null }))], seen };
}
