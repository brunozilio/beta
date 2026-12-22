const ID = "[0-9a-f-]{36}";

export function readTask(hash, views) {
  const routes = views.map((view) => view.route).join("|");
  const found = String(hash).match(new RegExp(`^#/(${routes})/(${ID})(?:/(?:(?:${routes})/${ID}|choose))?$`));
  return found && { id: found[2], look: views.find((view) => view.route === found[1]).id };
}

export function taskHash({ id, look }, views) {
  return `#/${(views.find((each) => each.id === look) || views[0]).route}/${id}`;
}

export function askedAside(event) {
  if (event.type === "auxclick") return event.button === 1;
  return event.button === 0 && Boolean(event.metaKey || event.ctrlKey);
}
