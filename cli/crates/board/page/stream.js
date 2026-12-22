import { h } from "./dom.js";
import { createFollow, growth } from "./follow.js";
import { createKept, place } from "./kept.js";
import { keepPlace, nearby } from "./pinned.js";
import { createPressing } from "./pressing.js";
import { keepFocus } from "./reviewstep.js";

export function createStream({ repaint, editing, still = () => false, scrolled = () => {} }) {
  const inner = h("div.timeline-inner");
  const scroller = h("div.timeline", {}, inner);
  const follow = createFollow(scroller);
  const pressing = createPressing(inner, { repaint, editing });
  const grow = new ResizeObserver(() => still() || pressing.down() || follow.settle());
  grow.observe(inner);
  scroller.addEventListener("scroll", () => {
    follow.heard();
    scrolled();
  });
  inner.addEventListener("click", (event) => event.target.closest?.(".pv-fold, .pv-more") && follow.set(false), true);
  inner.addEventListener("animationend", ({ target }) => {
    target.classList.remove("enter", "lit", "opening");
    if (target.classList.contains("closing")) target.remove();
  });

  const laid = (parent, nodes) => {
    const stale = place(parent, nodes, pressing.holding());
    if (stale) pressing.kept(true);
    return stale;
  };
  const grips = (node) => {
    const holds = pressing.holding()?.(node) || false;
    if (holds) pressing.kept(true);
    return holds;
  };

  function draw(nodes, { turning = false, fixed = false } = {}) {
    const focusedField = document.activeElement?.closest?.(".tl-ask") ? document.activeElement.selectionStart : null;
    const paint = () => keepFocus(inner, () => laid(inner, nodes));
    follow.still() && !fixed ? keepPlace(scroller, inner, paint) : paint();
    if (focusedField !== null) {
      const input = inner.querySelector(".tl-ask input");
      input?.focus();
      input?.setSelectionRange(focusedField, focusedField);
    }
    if (!turning) follow.settle();
  }

  const toggles = (expanded, paint) => (key) => {
    expanded.has(key) ? expanded.delete(key) : expanded.add(key);
    pressing.turn(() => follow.turn(paint, () => growth(inner)));
  };

  return {
    scroller,
    inner,
    follow,
    draw,
    toggles,
    waits: pressing.waits,
    lent: { kept: createKept(), place: laid, grips, near: () => nearby(scroller, inner, ".tl-edit"), reads: () => !follow.on() },
    stop: () => {
      grow.disconnect();
      pressing.stop();
    },
  };
}
