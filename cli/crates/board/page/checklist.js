import { openMenu, toggleMenu } from "./menu.js";

export function openChecklist({ groups, ...options }) {
  let field = null;

  function show(query, instant) {
    const kept = groups().map((group) => ({ ...group, items: group.items.map((item) => (item.leaves ? item : { ...item, run: () => again(item) })) }));
    (instant ? openMenu : toggleMenu)({ ...options, groups: kept, instant });
    field = document.activeElement?.matches?.(".sel-input") ? document.activeElement : null;
    if (!query || !field) return;
    field.value = query;
    field.dispatchEvent(new Event("input"));
  }

  function again(item) {
    const query = field?.value || "";
    item.run();
    if (options.anchor.isConnected) show(query, true);
  }

  show("", false);
}
