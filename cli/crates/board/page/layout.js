const ID = "[0-9a-f-]{36}";
const EMPTY = { look: "", id: "" };

const same = (one, other) => Boolean(one && other && one.look === other.look && one.id === other.id);

export function tasked(view) {
  const panes = (view.panes?.length ? view.panes : [{ look: "activity", id: view.id }]).slice(0, 2);
  if (same(panes[0], panes[1])) panes.splice(view.at === 1 ? 0 : 1, 1);
  const at = panes.length > 1 && view.at === 1 ? 1 : 0;
  return { name: "card", panes, at, id: panes[at].id || panes[0].id };
}

export function readPanes(hash, views) {
  const routes = views.map((view) => view.route).join("|");
  const found = String(hash).match(new RegExp(`^#\\/(${routes})\\/(${ID})(?:\\/(?:(${routes})\\/(${ID})|(choose)))?$`));
  if (!found) return null;
  const look = (route) => views.find((view) => view.route === route).id;
  const panes = [{ look: look(found[1]), id: found[2] }];
  if (found[3]) panes.push({ look: look(found[3]), id: found[4] });
  else if (found[5]) panes.push({ ...EMPTY });
  return panes;
}

export function panesHash(view, views) {
  const part = (pane) => (pane.id ? `${views.find((each) => each.id === pane.look)?.route || views[0].route}/${pane.id}` : "choose");
  return `#/${tasked(view).panes.map(part).join("/")}`;
}

export function opened(before, next) {
  if (next.panes) return tasked(next);
  if (before?.name !== "card" || before.panes?.length !== 2) return tasked({ id: next.id });
  const panes = before.panes.map((pane, at) => (at === before.at ? { look: "activity", id: next.id } : pane));
  const other = panes.findIndex((pane, at) => at !== before.at && same(pane, panes[before.at]));
  return tasked({ panes, at: other >= 0 ? other : before.at });
}

export function settled(view, known) {
  const panes = tasked(view).panes.filter((pane) => !pane.id || known(pane.id));
  if (!panes.length || !panes[0].id) return { name: "board" };
  return tasked({ panes, at: panes.length === tasked(view).panes.length ? view.at : 0 });
}

export function beside(view, look, id) {
  const now = tasked(view);
  const kept = now.panes[0];
  if (same(kept, { look, id })) return tasked({ panes: [kept], at: 0 });
  return tasked({ panes: [kept, { look, id }], at: 1 });
}

export function chosen(view) {
  return tasked({ panes: [tasked(view).panes[0], { ...EMPTY }], at: 1 });
}

export function closed(view, at) {
  const now = tasked(view);
  return tasked({ panes: now.panes.filter((_pane, index) => index !== at), at: 0 });
}

export function swapped(view) {
  const now = tasked(view);
  return tasked({ panes: [...now.panes].reverse(), at: now.panes.length - 1 - now.at });
}

export function placed(view, at, pane) {
  const now = tasked(view);
  const panes = now.panes.map((each, index) => (index === at ? pane : each));
  return tasked({ panes, at });
}

export function focused(view, at) {
  const now = tasked(view);
  return tasked({ ...now, at });
}
