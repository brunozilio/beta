const KEPT = "board.folded";
const SHUT = new Set(["column:done", "tasks:shipped"]);

function kept(store) {
  try {
    const read = JSON.parse(store?.getItem(KEPT) || "null");
    return read && typeof read === "object" ? read : {};
  } catch {
    return {};
  }
}

export function folded(name, store = globalThis.localStorage) {
  const choice = kept(store)[name];
  return typeof choice === "boolean" ? choice : SHUT.has(name);
}

export function fold(name, shut, store = globalThis.localStorage) {
  store?.setItem(KEPT, JSON.stringify({ ...kept(store), [name]: shut }));
}
