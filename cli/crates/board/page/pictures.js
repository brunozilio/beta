import { h } from "./dom.js";
import { spoke, t } from "./words.js";

export const KINDS = ["image/png", "image/jpeg", "image/gif", "image/webp"];
export const MOST = 5;
const LONGEST = 2000;
const LARGEST = 4 * 1024 * 1024;

export function fitted(width, height) {
  const scale = Math.min(1, LONGEST / Math.max(width, height));
  return [Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale))];
}

export function roomFor(have, offered) {
  return Math.max(0, Math.min(offered, MOST - have));
}

export function imagesIn(transfer) {
  return [...(transfer?.files || [])].filter((file) => file.type.startsWith("image/"));
}

function read(file) {
  return new Promise((done, failed) => {
    const reader = new FileReader();
    reader.onload = () => done(reader.result);
    reader.onerror = () => failed(reader.error);
    reader.readAsDataURL(file);
  });
}

export async function pictureOf(file) {
  const bitmap = await createImageBitmap(file);
  const [width, height] = fitted(bitmap.width, bitmap.height);
  if (KINDS.includes(file.type) && width === bitmap.width && height === bitmap.height && file.size <= LARGEST) return read(file);
  const canvas = h("canvas", { width, height });
  canvas.getContext("2d").drawImage(bitmap, 0, 0, width, height);
  const png = canvas.toDataURL("image/png");
  return png.length <= LARGEST ? png : canvas.toDataURL("image/jpeg", 0.85);
}

export const dataOf = (url) => url.slice(url.indexOf(",") + 1);

export function chooseImages(took) {
  const input = h("input", { type: "file", accept: KINDS.join(","), multiple: true });
  input.addEventListener("change", () => took(imagesIn(input)));
  input.click();
}

export function shownImages(card, names, alone = false) {
  if (!names?.length) return null;
  const each = (name) => {
    const source = spoke(`/api/cards/${card.id}/image?name=${encodeURIComponent(name)}`);
    return h("a", { href: source, target: "_blank", rel: "noreferrer" }, h("img", { src: source, alt: t("Attached image"), loading: "lazy" }));
  };
  return h(`div.shots${alone ? ".alone" : ""}`, {}, names.map(each));
}
