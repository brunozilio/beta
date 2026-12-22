import { h } from "./dom.js";

const SLIDE = 220;

export const bulkOf = (file) => file.added + file.removed;

export function bySize(files) {
  return [...files].sort((one, other) => bulkOf(other) - bulkOf(one) || (one.path < other.path ? -1 : 1));
}

export function asBefore(files, paths) {
  const at = new Map(paths.map((path, index) => [path, index]));
  const known = files.filter((file) => at.has(file.path)).sort((one, other) => at.get(one.path) - at.get(other.path));
  return [...known, ...bySize(files.filter((file) => !at.has(file.path)))];
}

export function figuresOf(file) {
  return [file.added ? `+${file.added}` : "", file.removed ? `−${file.removed}` : ""].filter(Boolean).join(" ");
}

export function bar(file, most) {
  const part = (kind, count) => (count ? h(`i.${kind}`, { style: { width: `${(count / most) * 100}%` } }) : null);
  return h("span.cfile-bar", { "aria-hidden": "true" }, part("grew", file.added), part("shrank", file.removed));
}

export function slid(rows, calm, paint) {
  const topOf = (row) => row.getBoundingClientRect().top;
  const before = calm ? [] : rows.filter((row) => row.isConnected).map((row) => [row, topOf(row)]);
  paint();
  for (const [row, top] of before) {
    const moved = row.isConnected ? top - topOf(row) : 0;
    if (Math.abs(moved) > 1) row.animate([{ transform: `translateY(${moved}px)` }, { transform: "none" }], { duration: SLIDE, easing: "cubic-bezier(0.23, 1, 0.32, 1)" });
  }
}
