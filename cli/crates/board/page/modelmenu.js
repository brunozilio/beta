import { logo } from "./logos.js";
import { byProvider } from "./models.js";

export const SEARCHED = 8;
export const MODELS_WIDTH = 260;

export function modelGroups(rows, pick) {
  return byProvider(rows).map(({ brand, name, rows }) => ({
    label: name,
    icon: logo(brand),
    items: rows.map((row) => ({ label: row.title, match: name, on: row.on, run: () => pick(row.value) })),
  }));
}
