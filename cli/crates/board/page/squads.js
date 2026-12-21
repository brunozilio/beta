const LISTS = ["folders", "members"];

export const KEPT = ["name", "folders", "members", "context"];

export function cloneOf(path) {
  const found = String(path || "").match(/\/repos\/[^/]+\/([^/]+\/[^/]+)$/);
  return found ? found[1] : "";
}

export function valueOf(project, field) {
  const value = project?.[field];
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

export function strangers(people, members) {
  return people.filter((each) => !members.includes(each.id));
}
