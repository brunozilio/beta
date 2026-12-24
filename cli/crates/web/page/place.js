const KEPT = "place";
const LONGEST = 200;

export const NEXT = "next";

export const remember = () => sessionStorage.setItem(NEXT, location.pathname + location.search);

export function placeIn(hash) {
  const text = String(hash ?? "");
  return text.length <= LONGEST && /^#\/[\w/-]*$/.test(text) ? text : "";
}

export function keepPlace(store = sessionStorage, at = location) {
  store.setItem(KEPT, placeIn(at.hash));
}

export function keptPlace(store = sessionStorage) {
  const place = placeIn(store.getItem(KEPT));
  store.removeItem(KEPT);
  return `/${place}`;
}

export function enterBoard(at = location) {
  const place = placeIn(at.hash);
  if (place && at.pathname === "/") at.reload();
  else at.replace(`/${place}`);
}
