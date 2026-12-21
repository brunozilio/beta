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
  const many = new Set(ids.map(brandOf)).size > 1;
  const twice = (id) => ids.filter((each) => brandOf(each) === brandOf(id) && modelLabel(each) === modelLabel(id)).length > 1;
  return ids.map((id) => ({ value: id, title: twice(id) ? id.replace(/^[^:]*:/, "") : modelLabel(id), line: many ? brandName(brandOf(id)) : "" }));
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
  const ids = chosen && !models.includes(chosen) ? [...models, chosen] : models;
  return [{ value: "", title: t("Default"), line: modelLabel(current) }, ...modelChoices(ids)].map((row) => ({ ...row, on: row.value === (chosen || "") }));
}
