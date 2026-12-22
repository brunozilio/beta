const SILENT = new Set(["Escape", "Shift", "CapsLock"]);
const FIELDS = "input:not([type='checkbox']), textarea, [contenteditable]";

export function steers(event) {
  if (event.metaKey || event.ctrlKey || event.altKey || SILENT.has(event.key)) return false;
  return event.target?.closest?.(FIELDS) ? event.key === "Tab" && !event.defaultPrevented : true;
}

export function watchFocus(page = window, root = document.documentElement) {
  page.addEventListener("pointerdown", () => (root.dataset.by = "hand"), true);
  page.addEventListener("keydown", (event) => steers(event) && (root.dataset.by = "keys"));
}
