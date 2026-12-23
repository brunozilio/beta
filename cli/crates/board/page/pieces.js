import { spoke, t } from "./words.js";

const texts = new Map();
const MOST = 60;

export const isDrawn = (file) => /\.(svg|html|md)$/.test(file.file);
export const isFilm = (file) => /\.(mp4|webm)$/.test(file.file);
export const endingOf = (file) => file.file.split(".").pop();
export const addressOf = (id, file) => spoke(`/api/cards/${id}/piece?name=${encodeURIComponent(file.file)}`);

export function textOf(id, file) {
  if (!isDrawn(file)) return Promise.resolve("");
  const key = `${id}/${file.file}`;
  if (!texts.has(key)) {
    if (texts.size >= MOST) texts.delete(texts.keys().next().value);
    const asked = fetch(addressOf(id, file)).then((answer) => (answer.ok ? answer.text() : Promise.reject(new Error(String(answer.status)))));
    texts.set(key, asked);
    asked.catch(() => texts.delete(key));
  }
  return texts.get(key);
}

export function nameOf(kind, file, at) {
  if (file.name) return file.name;
  return kind === "video" ? t("Scene {}", at + 1) : t("Version {}", at + 1);
}
