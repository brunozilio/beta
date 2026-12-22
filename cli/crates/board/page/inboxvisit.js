import { h } from "./dom.js";
import { many } from "./words.js";

export function createVisit() {
  const met = new Set();
  let over = false;
  return {
    opened(keys) {
      if (over || !keys.length) met.clear();
      over = false;
    },
    seen(keys) {
      for (const key of keys) met.add(key);
      over = met.size > 0 && !keys.length;
      return { left: keys.length, part: met.size ? (met.size - keys.length) / met.size : 0 };
    },
  };
}

export function progressLine() {
  const said = h("span");
  const fill = h("i");
  const element = h("div.in-left", { role: "status", hidden: true }, said, h("span.in-bar", { "aria-hidden": "true" }, fill));
  let text = "";
  function update({ left, part }) {
    element.hidden = !left;
    fill.style.width = `${part * 100}%`;
    const now = left ? many("{} left|one", "{} left", left) : "";
    if (now === text) return;
    text = now;
    said.textContent = now;
  }
  return { element, update };
}
