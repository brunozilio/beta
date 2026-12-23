export function owns(card, me) {
  const owner = card?.owner?.id || "";
  return Boolean(me) && (!owner || owner === me);
}

function leftBehind(card, people) {
  return people.length > 0 && !people.some((each) => each.id === card.owner?.id);
}

export function rightsOn(card, { me, may, people = [] }) {
  if (!card?.owner?.id || owns(card, me) || (may.manage && leftBehind(card, people))) return may;
  return { ...may, drive: false, approve: false };
}
