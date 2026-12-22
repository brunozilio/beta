const ANCHORS = 40;
const boxOf = (node) => node.getBoundingClientRect();

export function nearby(scroller, inner, wanted) {
  const { top, bottom } = boxOf(scroller);
  const ids = new Set();
  for (const node of inner.querySelectorAll(wanted)) {
    const box = boxOf(node);
    if (box.bottom > top && box.top < bottom) ids.add(node.dataset.item.replace(/:0$/, ""));
  }
  return ids;
}

export function keepPlace(scroller, inner, paint) {
  const { top } = boxOf(scroller);
  const rows = [...inner.children];
  let from = 0;
  for (let to = rows.length; from < to; ) {
    const middle = (from + to) >> 1;
    if (boxOf(rows[middle]).bottom > top) to = middle;
    else from = middle + 1;
  }
  const held = rows.slice(from, from + ANCHORS).filter((node) => node.dataset.item).map((node) => [node.dataset.item, boxOf(node).top]);
  paint();
  const now = new Map([...inner.children].map((node) => [node.dataset.item, node]));
  const found = held.find(([key]) => now.has(key));
  if (!found) return;
  const moved = boxOf(now.get(found[0])).top - found[1];
  if (Math.abs(moved) > 0.5) scroller.scrollTop += moved;
}
