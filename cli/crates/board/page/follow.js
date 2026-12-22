export const NEAR = 80;

export function createFollow(scroller) {
  let on = true;
  let slack = 0;
  let least = 0;
  let last = scroller.scrollTop;
  const gap = () => scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight;
  const kept = () => (last = scroller.scrollTop);

  function set(value) {
    on = value;
    slack = least = 0;
    kept();
  }

  function settle() {
    if (!on) return kept();
    if (gap() > slack + 1) {
      slack = least = 0;
      scroller.scrollTop = scroller.scrollHeight;
    } else slack = Math.max(least, gap());
    kept();
  }

  function heard() {
    const before = last;
    if (kept() === before) return;
    if (gap() < NEAR) set(true);
    else if (last < before) set(false);
  }

  function turn(paint, growing) {
    const before = gap();
    slack = Infinity;
    paint();
    const after = Math.max(0, gap() + growing());
    const held = after >= NEAR && after > before ? Infinity : after;
    least = on ? held : 0;
    slack = on ? Math.max(least, gap()) : 0;
    kept();
  }

  return { on: () => on, still: () => !on || slack > 0, set, settle, heard, turn };
}

export function growth(inner) {
  const sum = (look, size) => [...inner.querySelectorAll(look)].reduce((total, fold) => total + size(fold), 0);
  const free = inner.lastElementChild ? inner.getBoundingClientRect().bottom - inner.lastElementChild.getBoundingClientRect().bottom : 0;
  return sum(".fold.opening", (fold) => fold.firstElementChild.scrollHeight - fold.offsetHeight) - sum(".fold.closing", (fold) => fold.offsetHeight) - Math.max(0, free);
}
