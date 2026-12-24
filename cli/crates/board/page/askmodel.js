let asker = null;

export function askedBy(ask) {
  asker = ask;
}

export function askModel(id, then) {
  asker?.(id, then);
}
