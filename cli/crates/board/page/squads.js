const LISTS = ["folders", "members"];

const EVERYTHING = "merge";

export const KEPT = ["name", "folders", "members", "limit", "autonomy", "context"];

export function cloneOf(path) {
  const found = String(path || "").match(/\/repos\/[^/]+\/([^/]+\/[^/]+)$/);
  return found ? found[1] : "";
}

export function valueOf(project, field) {
  const value = project?.[field];
  if (field === "limit") return String(value || "");
  if (field === "autonomy") return value || EVERYTHING;
  return LISTS.includes(field) ? [...(value || [])] : value || "";
}

export function changed(draft, saved, fields) {
  return fields.some((field) => JSON.stringify(draft[field]) !== JSON.stringify(valueOf(saved, field)));
}

export function optionsOf(source, value) {
  const options = [...(source.spaces || [])];
  if (value && !options.some((each) => each.key === value)) options.unshift({ key: value, name: value });
  return options;
}

export function moved(ids, at, by) {
  const here = ids.indexOf(at);
  return ids[Math.min(Math.max(here + by, 0), ids.length - 1)];
}

export function initialOf(name) {
  const [first] = new Intl.Segmenter().segment(String(name || "").trim());
  return first ? first.segment.toLocaleUpperCase() : "";
}
