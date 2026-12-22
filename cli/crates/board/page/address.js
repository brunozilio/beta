const ID = "[0-9a-f-]{36}";

export function readTask(hash, views) {
  const routes = views.map((view) => view.route).join("|");
  const found = String(hash).match(new RegExp(`^#/(${routes})/(${ID})(?:/(?:(?:${routes})/${ID}|choose|(job|agent)/([\\w-]{1,80})))?$`));
  if (!found) return null;
  const look = views.find((view) => view.route === found[1]).id;
  return { id: found[2], look, ...(found[3] ? { part: { kind: found[3], id: found[4] } } : {}) };
}

export function taskHash({ id, look, part }, views) {
  const view = views.find((each) => each.id === look) || views[0];
  return `#/${view.route}/${id}${part && view === views[0] ? `/${part.kind}/${part.id}` : ""}`;
}

export function askedAside(event) {
  if (event.type === "auxclick") return event.button === 1;
  return event.button === 0 && Boolean(event.metaKey || event.ctrlKey);
}
