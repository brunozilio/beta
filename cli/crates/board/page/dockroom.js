const SIDES = ["before", "after"];

export function roomOf(panel, centre) {
  if (!centre.width) return null;
  return { before: Math.max(0, Math.round(centre.left - panel.left)), after: Math.max(0, Math.round(panel.right - centre.right)) };
}

export function holdDock(panel, room) {
  for (const side of SIDES) {
    if (room) panel.style.setProperty(`--dock-${side}`, `${room[side]}px`);
    else panel.style.removeProperty(`--dock-${side}`);
  }
}
