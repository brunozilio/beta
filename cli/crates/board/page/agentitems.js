const OPEN = new Set(["running", "pending"]);

export function settledUpTo(items) {
  const open = items.findIndex((item) => OPEN.has(item.status));
  return open < 0 ? Math.max(0, items.length - 1) : Math.min(open, items.length - 1);
}

export function joinedWith(before, found) {
  const { items, first, from, ...record } = found;
  if (!before || from < before.first || from > before.first + before.items.length) return { record, first, items };
  const kept = before.items.slice(Math.max(0, first - before.first), from - before.first);
  return { record, first, items: [...kept, ...items] };
}

export const agentRows = (card, thread) => (card?.items || []).filter((item) => item.kind === "agent" && item.call === thread);
