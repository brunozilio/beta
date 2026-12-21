const filled = new Map();

export function fill(name, make) {
  filled.set(name, make);
}

export function slot(name, ...args) {
  const make = filled.get(name);
  return make ? make(...args) || null : null;
}
