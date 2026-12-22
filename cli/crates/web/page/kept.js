const KEPT = "typing";

export function keepTyped(person, typed, store = sessionStorage) {
  const kept = (what) => store.setItem(KEPT, JSON.stringify({ person, typed: what }));
  try {
    kept(typed);
  } catch {
    kept(null);
  }
}

function read(store) {
  try {
    return JSON.parse(store.getItem(KEPT));
  } catch {
    return null;
  }
}

export function endedNote(words, store = sessionStorage) {
  const kept = read(store);
  if (!kept) return "";
  return kept.typed ? words.endedtyped : words.ended;
}

export function forgetTyped(store = sessionStorage) {
  store.removeItem(KEPT);
}

export function typedBy(person, store = sessionStorage) {
  const kept = read(store);
  forgetTyped(store);
  return person && kept?.person === person ? kept.typed : null;
}
