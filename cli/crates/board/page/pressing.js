const EDITORS = ".cmt-pop, .bf-doc";

export function createPressing(inner, { repaint, editing = () => false }) {
  let down = false;
  let late = false;
  let stale = false;
  let turning = false;

  function press(event) {
    if (event.type === "keydown" ? event.key === " " && event.target.closest?.("button") : event.button === 0) down = true;
  }

  function release() {
    if (!down) return;
    setTimeout(() => {
      down = false;
      if (!late) return;
      late = false;
      requestAnimationFrame(() => setTimeout(repaint, 0));
    }, 0);
  }

  const moved = (event) => down && event.pointerType === "mouse" && !event.buttons && release();

  function selected() {
    const selection = window.getSelection();
    return selection && !selection.isCollapsed ? selection : null;
  }

  function holding() {
    const focused = document.activeElement;
    const writes = focused?.closest?.(EDITORS) || (focused?.closest?.(".pe") && editing());
    const selection = turning ? null : selected();
    const places = [writes ? focused : null, selection?.anchorNode, selection?.focusNode].filter((each) => each && inner.contains(each));
    return places.length ? (node) => places.some((each) => node.contains(each)) : undefined;
  }

  function freed() {
    if (!stale || down || selected()) return;
    stale = false;
    repaint();
  }

  inner.addEventListener("pointerdown", press, true);
  inner.addEventListener("keydown", press, true);
  const ends = [["pointerup", release], ["pointercancel", release], ["keyup", release], ["blur", release], ["pointermove", moved]];
  for (const [name, heard] of ends) window.addEventListener(name, heard, true);
  document.addEventListener("selectionchange", freed);

  return {
    holding,
    down: () => down,
    waits: () => (late = down && !turning),
    kept: (some) => (stale = some),
    turn: (work) => {
      turning = true;
      try {
        work();
      } finally {
        turning = false;
      }
    },
    stop: () => {
      for (const [name, heard] of ends) window.removeEventListener(name, heard, true);
      document.removeEventListener("selectionchange", freed);
    },
  };
}
