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
