import { h, icon } from "./dom.js";
import { NARROW } from "./rail.js";
import { t } from "./words.js";

const FAR = 80;

export const sheeted = () => window.innerWidth <= NARROW;

function dragged(bar, box, shut, close) {
  let from = null;
  const moved = (event) => Math.max(0, event.clientY - from);
  const rest = () => {
    from = null;
    Object.assign(box.style, { transform: "", transition: "" });
  };
  bar.addEventListener("pointerdown", (event) => {
    if (shut.contains(event.target)) return;
    from = event.clientY;
    box.style.transition = "none";
    bar.setPointerCapture?.(event.pointerId);
  });
  bar.addEventListener("pointermove", (event) => {
    if (from !== null) box.style.transform = `translateY(${moved(event)}px)`;
  });
  bar.addEventListener("pointerup", (event) => {
    if (from === null) return;
    const far = moved(event) > FAR;
    rest();
    if (far) close();
  });
  bar.addEventListener("pointercancel", rest);
}

export function createSheet({ box, title, close }) {
  const shut = h("button.icon-btn.sheet-close", { type: "button", "aria-label": t("Close"), onclick: close }, icon("x"));
  const bar = h("div.sheet-bar", {}, h("b.sheet-title", {}, title), shut);
  const scrim = h("div.sheet-scrim", { onclick: close });
  const view = window.visualViewport;

  function place() {
    const height = view ? view.height : window.innerHeight;
    const under = view ? Math.max(0, window.innerHeight - view.height - view.offsetTop) : 0;
    box.style.setProperty("--sheet-view", `${height}px`);
    box.style.setProperty("--sheet-under", `${under}px`);
  }

  function open() {
    document.body.append(scrim, box);
    place();
    view?.addEventListener("resize", place);
    view?.addEventListener("scroll", place);
  }

  function remove() {
    view?.removeEventListener("resize", place);
    view?.removeEventListener("scroll", place);
    scrim.remove();
  }

  dragged(bar, box, shut, close);
  return { bar, open, place, remove };
}
