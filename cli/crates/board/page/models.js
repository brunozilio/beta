import { brandName, brandOf } from "./logos.js";
import { t } from "./words.js";

export function modelLabel(model) {
  const id = String(model || "").replace(/^[^:]*:/, "");
  const found = id.match(/(opus|sonnet|haiku|fable)-(\d+)(?:[-.](\d{1,2})(?!\d))?/i);
  if (!found) return id || t("Default model");
  const name = found[1][0].toUpperCase() + found[1].slice(1);
  return `${name} ${found[2]}${found[3] ? `.${found[3]}` : ""}`;
}

export function modelChoices(ids) {
  const twice = (id) => ids.filter((each) => brandOf(each) === brandOf(id) && modelLabel(each) === modelLabel(id)).length > 1;
  return ids.map((id) => ({ value: id, title: twice(id) ? id.replace(/^[^:]*:/, "") : modelLabel(id) }));
}

export const EFFORTS = [
  { value: "low", label: () => t("Low") },
  { value: "medium", label: () => t("Medium") },
  { value: "high", label: () => t("High") },
  { value: "xhigh", label: () => t("Extra high") },
  { value: "max", label: () => t("Max") },
];

export function effortLabel(value) {
  return (EFFORTS.find((each) => each.value === value) || EFFORTS[2]).label();
}

export function modelRows(models, current, chosen) {
  const wanted = chosen || current;
  const ids = [...new Set([...models, current, chosen].filter((id) => id && brandOf(id) !== "local"))];
  return modelChoices(ids).map((row) => ({ ...row, on: row.value === wanted }));
}

export function byProvider(rows) {
  const brands = [...new Set(rows.map((row) => brandOf(row.value)))];
  return brands.map((brand) => ({ brand, name: brandName(brand), rows: rows.filter((row) => brandOf(row.value) === brand) }));
}

const FAMILIES = ["haiku", "sonnet", "opus", "fable"];
const ONE = ["low", "medium", "high", "xhigh"];

function strength(id) {
  const found = String(id).replace(/^[^:]*:/, "").match(/(haiku|sonnet|opus|fable)-(\d+)(?:[-.](\d{1,2})(?!\d))?/i);
  if (!found) return null;
  return { family: FAMILIES.indexOf(found[1].toLowerCase()), version: Number(found[2]) * 100 + Number(found[3] || 0), length: String(id).length };
}

function stronger(a, b) {
  return a.version - b.version || b.length - a.length;
}

function newestOfEach(ids) {
  const best = new Map();
  for (const id of ids) {
    const power = strength(id);
    if (!power) continue;
    const kept = best.get(power.family);
    if (!kept || stronger(power, kept.power) > 0) best.set(power.family, { id, power });
  }
  return [...best.keys()].sort((a, b) => a - b).map((family) => best.get(family).id);
}

function efforts(index, count) {
  if (index === count - 1) return ONE;
  return index === 0 ? ["high"] : ["low", "medium"];
}

export function rangeOf(models, model) {
  const ids = [...new Set([...models, model].filter((id) => id && brandOf(id) === brandOf(model)))];
  const ranked = newestOfEach(ids);
  if (ranked.length < 2) return [];
  return ranked.flatMap((id, index) => efforts(index, ranked.length).map((effort) => ({ model: id, effort })));
}

export function powerOf(models, model, effort) {
  const range = rangeOf(models, model);
  const across = range.findIndex((stop) => stop.model === model && stop.effort === effort);
  if (across >= 0) return { stops: range, at: across, range: true };
  const alone = ONE.map((each) => ({ model, effort: each }));
  return { stops: alone, at: ONE.indexOf(effort), range: false };
}

export function stepped(at, key, count) {
  if (key === "ArrowRight") return Math.min(at + 1, count - 1);
  if (key === "ArrowLeft") return Math.max(at - 1, 0);
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  return at;
}

export function nearest(fraction, count) {
  return Math.round(Math.min(Math.max(fraction, 0), 1) * (count - 1));
}
