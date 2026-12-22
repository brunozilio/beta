const still = window.matchMedia("(prefers-reduced-motion: reduce)");

function token(name, fallback) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;
}

export function placesOf(list) {
  const frame = list.getBoundingClientRect();
  const place = (element) => {
    const rect = element.getBoundingClientRect();
    return [element.dataset.slot, { element, top: rect.top, at: { top: `${rect.top - frame.top + list.scrollTop}px`, left: `${rect.left - frame.left}px`, width: `${rect.width}px` } }];
  };
  return new Map([...list.querySelectorAll(".in-rows > .in-row")].map(place));
}

function away(quiet) {
  return quiet ? { opacity: 0 } : { opacity: 0, transform: "translateY(-8px)", filter: "blur(4px)" };
}

function shown(quiet) {
  return quiet ? { opacity: 1 } : { opacity: 1, transform: "none", filter: "blur(0)" };
}

function leave(list, { element, at }, timing) {
  element.classList.add("in-ghost");
  element.removeAttribute("data-id");
  element.removeAttribute("data-slot");
  element.setAttribute("aria-hidden", "true");
  element.inert = true;
  Object.assign(element.style, at);
  list.append(element);
  element.animate([shown(still.matches), away(still.matches)], { ...timing, fill: "forwards" }).finished.then(
    () => element.remove(),
    () => element.remove(),
  );
}

export function arrive(detail) {
  if (still.matches) return;
  detail.animate([{ opacity: 0, transform: "translateY(8px)" }, { opacity: 1, transform: "none" }], { duration: 220, easing: token("--ease-out", "ease-out") });
}

export function glide(list, before) {
  const easing = token("--ease-out", "ease-out");
  const regular = { duration: parseFloat(token("--regular", "250")) || 250, easing };
  const fade = { duration: parseFloat(token("--fade", "150")) || 150, easing };
  const now = placesOf(list);
  for (const [slot, place] of now) {
    const was = before.get(slot);
    if (!was) {
      place.element.animate([away(still.matches), shown(still.matches)], regular);
      continue;
    }
    const by = was.top - place.top;
    if (!still.matches && Math.abs(by) >= 1) place.element.animate([{ transform: `translateY(${by}px)` }, { transform: "none" }], regular);
  }
  for (const [slot, place] of before) if (!now.has(slot)) leave(list, place, fade);
}
