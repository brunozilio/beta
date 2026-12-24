import { brandName, brandOf } from "./logos.js";
import { t } from "./words.js";

export function modelLabel(model) {
  const id = String(model || "").replace(/^[^:]*:/, "");
  const found = id.match(/(opus|sonnet|haiku|fable)-(\d+)(?:[-.](\d{1,2})(?!\d))?/i);
  if (!found) return id || t("Choose a model");
  const name = found[1][0].toUpperCase() + found[1].slice(1);
  return `${name} ${found[2]}${found[3] ? `.${found[3]}` : ""}`;
}

export const offered = (model) => !/^local:|:auto$/.test(model);

export const alone = (opinion) => opinion?.by?.id === "server";

export const readingName = (opinion) => (alone(opinion) ? modelLabel(opinion.model) : t("Second opinion"));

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
  return EFFORTS[effortAt(value)].label();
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

export function effortAt(effort) {
  const at = EFFORTS.findIndex((each) => each.value === effort);
  return at < 0 ? EFFORTS.findIndex((each) => each.value === "high") : at;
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
