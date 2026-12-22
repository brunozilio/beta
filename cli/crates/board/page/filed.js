import { h, relative, split } from "./dom.js";
import { delta } from "./diffblock.js";
import { changeKept, fileCard, flip, isEdit, isOpen, pathOf, planFile } from "./edits.js";
import { quiet, runsOf } from "./explored.js";
import { working } from "./glyphs.js";
import { nameOf } from "./reviewsteps.js";
import { t } from "./words.js";

export const files = (item, asking = "") => isEdit(item) && !planFile(item) && item.status !== "failed" && (item.status !== "running" || item.name !== asking);

export function namesOf(items, root) {
  const alike = new Map();
  for (const item of items) {
    if (!isEdit(item)) continue;
    const path = relative(pathOf(item), root);
    const base = split(path).base;
    if (!alike.has(base)) alike.set(base, new Map());
    alike.get(base).set(path, { path });
  }
  return new Map([...alike.values()].flatMap((twins) => [...twins.values()].map((file) => [file.path, nameOf(file, [...twins.values()])])));
}

export function stretchesOf(drawn, { live = false, asking = "" } = {}) {
  const parts = [];
  let plain = [];
  let edited = null;
  let tail = [];
  let absorbed = false;

  function close() {
    if (!edited) return;
    parts.push({ plain, absorbed }, { files: [...edited.values()] });
    [plain, edited, tail, absorbed] = [tail, null, [], false];
  }

  for (const each of drawn) {
    if (each.path !== undefined) {
      edited ||= new Map();
      if (tail.length) absorbed = true;
      plain.push(...tail);
      tail = [];
      const file = edited.get(each.path) || { path: each.path, items: [] };
      edited.delete(each.path);
      edited.set(each.path, file);
      file.items.push(each.item);
    } else if (edited && quiet(each.item, asking) && !each.stands) tail.push(each);
    else {
      close();
      plain.push(each);
    }
  }
  const now = live && Boolean(edited);
  const alone = now && !tail.length;
  close();
  if (now) parts.at(-1).files.at(-1).current = true;
  if (alone) parts.at(-1).files.at(-1).live = true;
  parts.push({ plain, absorbed: false });
  return parts.flatMap((part, at) => part.files || runsOf(part.plain, { live: live && !alone && at === parts.length - 1, asking, mused: part.absorbed }));
}

function counted(items) {
  const changes = items.map(changeKept);
  const sum = (name) => changes.reduce((total, change) => total + change[name], 0);
  return { added: sum("added"), removed: sum("removed") };
}

export function fileLine({ path, items, live = false, current = false }, ctx, { row, step, keep, moves, turned }) {
  const id = items[0].id;
  const own = new Set(current || ctx.beheld?.has(id) ? [id] : []);
  const name = ctx.names.get(path) || path;

  function build(view) {
    const open = isOpen(id, view.expanded, own) || (!view.expanded.has(`${id}:shut`) && items.some((item) => view.expanded.has(item.id)));
    const moved = moves(id);
    const { added, removed } = counted(items);
    const times = items.length > 1 ? `${items.length}×` : "";
    const shown = view.expanded.has(`${id}:open`) || !own.size ? items : items.slice(-1);
    const turn = () => {
      turned(id);
      flip(id, open, ctx);
    };
    const head = row({ mark: live ? working() : "pencil", code: name, dim: times, hint: path, aside: added || removed ? delta(added, removed) : null, open, moved, controls: `fold-${id}`, focus: `edit:${id}`, onToggle: turn });
    head.setAttribute("aria-label", [`${live ? t("Edit|tool") : t("Edited")} ${path}`, times, added ? `+${added}` : "", removed ? `−${removed}` : ""].filter(Boolean).join(" "));
    const fold = open || moved ? h(`div.fold${moved ? (open ? ".opening" : ".closing") : ""}`, { id: `fold-${id}` }, h("div.fold-in", {}, fileCard({ path, items: shown }, view))) : null;
    const node = step(head, fold);
    node.classList.add("tl-filed");
    node.classList.toggle("tl-edit", open);
    node.classList.toggle("live", live);
    Object.assign(node.dataset, { item: `${id}:0`, run: `${id}:open`, holds: items.map((item) => item.id).join(" ") });
    return node;
  }

  return keep(ctx, `file-${id}`, [ctx.root, name, live, own.size, ...items], build);
}
