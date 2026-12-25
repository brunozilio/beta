function patched(card, { set, drop, items, count }) {
  const next = { ...card, ...set, items: [...(card.items || [])] };
  for (const name of drop || []) delete next[name];
  for (const [at, item] of items || []) next.items[at] = item;
  next.items.length = Math.min(next.items.length, count);
  return next;
}

const latest = (cards) => [...cards].sort((one, two) => two.updatedAt - one.updatedAt);

function placed(cards, card) {
  return latest(cards.some((each) => each.id === card.id) ? cards.map((each) => (each.id === card.id ? card : each)) : [card, ...cards]);
}

export const partly = (card) => !card || Boolean(card.glimpse);

export function heardTask(cards, told) {
  if (told.gone) return cards.filter((card) => card.id !== told.id);
  if (!told.task) return placed(cards, told);
  if (told.whole) return placed(cards, told.whole);
  const before = cards.find((card) => card.id === told.task);
  return partly(before) ? cards : placed(cards, patched(before, told.patch));
}

export function reloaded(before, cards, followed) {
  const whole = before.find((card) => card.id === followed && !partly(card));
  return whole ? cards.map((card) => (card.id === followed ? whole : card)) : cards;
}

export function adopted(card, answer) {
  if (card && answer?.id === card.id && (answer.updatedAt || 0) >= (card.updatedAt || 0)) Object.assign(card, answer);
}
