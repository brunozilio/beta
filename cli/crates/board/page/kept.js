export function alike(one, other) {
  if (Object.is(one, other)) return true;
  if (typeof one !== "object" || typeof other !== "object" || !one || !other) return false;
  if (Array.isArray(one) !== Array.isArray(other)) return false;
  const names = Object.keys(one);
  return names.length === Object.keys(other).length && names.every((name) => Object.hasOwn(other, name) && alike(one[name], other[name]));
}

const same = (one, other) => one.length === other.length && one.every((each, at) => Object.is(each, other[at]));

function recorded(raw, reads) {
  let on = true;
  const watched = {
    has: (key) => {
      const found = raw.has(key);
      if (on) reads.push([key, found]);
      return found;
    },
    add: (key) => raw.add(key),
    delete: (key) => raw.delete(key),
  };
  return { watched, stop: () => (on = false) };
}

const OWN = ["joined", "links"];

function settled(before, fresh) {
  if (!before || !fresh || before.tagName !== fresh.tagName) return fresh;
  const own = OWN.filter((name) => before.classList.contains(name));
  before.className = [fresh.className, ...own].join(" ");
  for (const name of Object.keys(before.dataset)) if (!(name in fresh.dataset)) delete before.dataset[name];
  Object.assign(before.dataset, fresh.dataset);
  before.replaceChildren(...fresh.childNodes);
  return before;
}

export function createKept() {
  let rows = new Map();
  let seen = new Map();
  let given = null;
  let items = [];

  function shared(now) {
    if (now === given) return items;
    given = now;
    const known = new Map(items.map((item) => [item.id, item]));
    const next = now.map((item) => {
      const before = known.get(item.id);
      return before && alike(before, item) ? before : item;
    });
    if (!same(next, items)) items = next;
    return items;
  }

  function row(ctx, key, deps, build, renew = null) {
    const before = rows.get(key);
    if (before?.deps && same(before.deps, deps) && before.reads.every(([name, on]) => ctx.expanded.has(name) === on)) {
      seen.set(key, before);
      return before.node;
    }
    if (before?.node && !renew && ctx.grips?.(before.node)) {
      seen.set(key, { ...before, deps: null });
      return before.node;
    }
    const reads = [];
    const { watched, stop } = recorded(ctx.expanded, reads);
    const view = Object.create(ctx, { expanded: { value: watched } });
    const renewed = before?.node && renew?.(before.node, view);
    const node = renewed ? before.node : settled(before?.node, build(view));
    stop();
    seen.set(key, { deps: renewed?.stale ? null : deps, reads, node });
    return node;
  }

  function finish() {
    rows = seen;
    seen = new Map();
  }

  return { shared, row, finish };
}

export function place(parent, nodes, holds = null) {
  const held = new Map((holds ? [...parent.children].filter(holds) : []).map((node) => [node.dataset.item, node]));
  const wanted = nodes.map((node) => (held.has(node.dataset.item) ? held.get(node.dataset.item) : node));
  const stay = new Set(wanted);
  for (const node of [...parent.children]) if (!stay.has(node)) node.remove();
  let at = parent.firstChild;
  for (const node of wanted) {
    if (node === at) at = at.nextSibling;
    else parent.insertBefore(node, at);
  }
  return wanted.some((node, index) => node !== nodes[index]);
}
