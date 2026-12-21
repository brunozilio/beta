export function squadOf({ squad, squads }) {
  return squads.find((each) => each.id === squad) || null;
}

export function ofSquad(cards, { squad, squads }) {
  if (!squad) return cards;
  return cards.filter((card) => !card.project || card.project === squad || !squads.some((each) => each.id === card.project));
}
