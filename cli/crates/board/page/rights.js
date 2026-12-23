export function owns(card, me) {
  const owner = card?.owner?.id || "";
  return Boolean(me) && (!owner || owner === me);
}

function leftBehind(card, people) {
  return people.length > 0 && !people.some((each) => each.id === card.owner?.id);
}

export function heldBy(card, { me, may, people = [] }) {
  if (!may.approve || !card?.owner?.id || card.column === "done" || rightsOn(card, { me, may, people }).approve) return "";
  return people.find((each) => each.id === card.owner.id)?.name || card.owner.name || card.owner.id;
}

export function rightsOn(card, { me, may, people = [] }) {
  if (!card?.owner?.id || owns(card, me) || (may.manage && leftBehind(card, people))) return may;
  return { ...may, drive: false, approve: false };
}
