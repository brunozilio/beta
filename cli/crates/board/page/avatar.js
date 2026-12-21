import { h, replace } from "./dom.js";
import { hueOf } from "./cardview.js";
import { dataOf } from "./pictures.js";
import { initials } from "./rail.js";

const pictures = new Map();
const PHOTO = "/api/profile/photo";

export function personOf(person, people = []) {
  const id = person?.id || "";
  const found = id ? people.find((each) => each.id === id) : null;
  const name = found?.name || person?.name || id;
  const photo = person?.photo ?? found?.photo ?? "";
  return { id, name, photo: typeof photo === "string" ? photo : "" };
}

export function pictureOf(id, photo, read = defaultRead) {
  if (!id || !photo) return Promise.resolve("");
  const key = `${id}\n${photo}`;
  const kept = pictures.get(key);
  if (kept) return kept.data !== undefined ? Promise.resolve(kept.data) : kept.waiting;
  const entry = {};
  entry.waiting = read(id)
    .then((data) => (entry.data = typeof data === "string" && data.startsWith("data:image/") ? data : ""))
    .catch(() => (pictures.delete(key), ""));
  pictures.set(key, entry);
  return entry.waiting;
}

export function forgetPicture(id) {
  for (const key of pictures.keys()) if (key.startsWith(`${id}\n`)) pictures.delete(key);
}

export function keepPicture(id, photo, data) {
  if (id && photo && data) pictures.set(`${id}\n${photo}`, { data });
}

async function defaultRead(id) {
  const response = await fetch(`${PHOTO}?id=${encodeURIComponent(id)}`, { credentials: "same-origin" });
  if (!response.ok) return "";
  const told = await response.json();
  return told.data || "";
}

function shown(face, data) {
  if (!data) return;
  face.classList.add("has-photo");
  replace(face, h("img", { src: data, alt: "", draggable: "false" }));
}

export function avatar(person, { tag = "span.card-face", people = [], label = false } = {}) {
  const who = personOf(person, people);
  const face = h(tag, { "aria-hidden": label ? null : "true", role: label ? "img" : null, "aria-label": label ? who.name : null, style: { "--hue": String(hueOf(who.id || who.name)) } }, initials(who.name));
  const kept = pictures.get(`${who.id}\n${who.photo}`);
  if (kept?.data) shown(face, kept.data);
  else if (who.photo) pictureOf(who.id, who.photo).then((data) => shown(face, data));
  return face;
}

export const SIDE = 256;

export function cropOf(width, height) {
  const side = Math.min(width, height);
  return { x: Math.floor((width - side) / 2), y: Math.floor((height - side) / 2), side };
}

export async function squarePhoto(file) {
  const bitmap = await createImageBitmap(file);
  const { x, y, side } = cropOf(bitmap.width, bitmap.height);
  const size = Math.min(SIDE, side);
  const canvas = h("canvas", { width: size, height: size });
  canvas.getContext("2d").drawImage(bitmap, x, y, side, side, 0, 0, size, size);
  bitmap.close?.();
  const webp = canvas.toDataURL("image/webp", 0.9);
  return webp.startsWith("data:image/webp") ? webp : canvas.toDataURL("image/png");
}

export function trackedNames(cards) {
  const names = new Set();
  for (const each of cards || []) {
    const name = typeof each?.assignee?.name === "string" ? each.assignee.name.trim() : "";
    if (name && !each.assignee.id) names.add(name);
  }
  return [...names].sort((one, two) => one.toLowerCase().localeCompare(two.toLowerCase()));
}

export function profileChanges(saved, draft) {
  const changes = [];
  if (draft.display.trim() !== saved.display) changes.push(["PUT", "/api/profile", { name: draft.display.trim() }]);
  if (draft.picture && draft.picture !== saved.picture) changes.push(["PUT", "/api/profile/photo", { photo: dataOf(draft.picture) }]);
  else if (!draft.picture && saved.picture) changes.push(["DELETE", "/api/profile/photo"]);
  return changes;
}
