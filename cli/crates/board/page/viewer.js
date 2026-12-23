import { h, replace } from "./dom.js";
import { canvasOf, sizeOf } from "./filming.js";
import { PAPER, paperOf } from "./paper.js";
import { addressOf, isDrawn, isFilm, nameOf, textOf } from "./pieces.js";
import { drive, preview } from "./preview.js";
import { createReel } from "./reel.js";
import { t } from "./words.js";

const PAGES = 40;

function thumbs(kind, each, picked, onPick) {
  if (each.length < 2) return null;
  const label = kind === "document" ? t("Pages") : t("Versions");
  return h(
    "div.piece-strip",
    { role: "group", "aria-label": label },
    each.map(({ name, view }, at) => h("button.piece-thumb", { type: "button", "aria-label": name, "aria-pressed": String(at === picked), "data-tip": name, "data-side": "top", onclick: () => onPick(at) }, view())),
  );
}

export function createViewer({ id, onOpen = null }) {
  const stage = h("div.piece-stage");
  const below = h("div.piece-below");
  const element = h("div.piece-viewer", {}, stage, below);
  let round = null;
  let at = 0;
  let count = 0;
  let turn = 0;
  let end = () => null;
  let led = null;

  const kind = () => round?.kind || "";

  function mark() {
    [...below.querySelectorAll(".piece-thumb")].forEach((each, index) => {
      each.setAttribute("aria-pressed", String(index === at));
      if (index === at) each.scrollIntoView({ block: "nearest", inline: "nearest" });
    });
  }

  function put(view, { width, height }) {
    stage.style.setProperty("--ratio", String(width / height));
    const open = onOpen ? h("button.piece-open", { type: "button", "aria-label": t("Enlarge"), onclick: () => onOpen() }) : null;
    replace(stage, view, open);
  }

  function picture(file, text, label) {
    if (isDrawn(file)) return put(canvasOf(text, { label }), sizeOf(text));
    const image = h("img", { src: addressOf(id, file), alt: label, onload: () => stage.style.setProperty("--ratio", String(image.naturalWidth / image.naturalHeight)) });
    return put(image, { width: 4, height: 5 });
  }

  function images(texts) {
    const { files } = round;
    count = files.length;
    const show = () => picture(files[at], texts[at], nameOf("image", files[at], at));
    const small = (file, index) => (isDrawn(file) ? canvasOf(texts[index], { label: "" }) : h("img", { src: addressOf(id, file), alt: "" }));
    show();
    replace(below, thumbs("image", files.map((file, index) => ({ name: nameOf("image", file, index), view: () => small(file, index) })), at, pick));
    return show;
  }

  function video(texts) {
    const film = round.files.find(isFilm);
    count = 1;
    if (film) {
      const player = h("video", { src: addressOf(id, film), controls: true, playsinline: true, preload: "metadata", "aria-label": nameOf("video", film, 0), onloadedmetadata: () => stage.style.setProperty("--ratio", String(player.videoWidth / player.videoHeight)) });
      stage.style.setProperty("--ratio", "0.5625");
      replace(stage, player);
      replace(below);
      return () => null;
    }
    const reel = createReel(round.files, texts);
    const { width, height } = sizeOf(texts[0]);
    stage.style.setProperty("--ratio", String(width / height));
    replace(stage, reel.stage);
    replace(below, reel.strip);
    end = reel.end;
    return () => null;
  }

  function paper(texts) {
    const [file] = round.files;
    count = 0;
    const sheet = (page, driven) => preview(paperOf(file.file, texts[0], page), { label: t("Page {}", page + 1), ...PAPER, driven });
    const main = sheet(at, true);
    const mine = turn;
    led = drive(main, ({ pages }) => {
      if (mine !== turn || !pages || count === Math.min(pages, PAGES)) return;
      count = Math.min(pages, PAGES);
      at = Math.min(at, count - 1);
      replace(below, thumbs("document", Array.from({ length: count }, (_, page) => ({ name: t("Page {}", page + 1), view: () => sheet(page, false) })), at, pick));
      show();
    });
    const show = () => led.tell({ act: "page", at });
    end = led.stop;
    put(main, PAPER);
    led.tell({ act: "pages" });
    return show;
  }

  let repaint = () => null;

  function pick(next) {
    at = Math.min(Math.max(next, 0), Math.max(0, count - 1));
    repaint();
    mark();
  }

  async function show(next, from = 0) {
    const mine = (turn += 1);
    const texts = await Promise.all(next.files.map((file) => textOf(id, file)));
    if (mine !== turn) return;
    end();
    end = () => null;
    led = null;
    round = next;
    at = Math.min(from, Math.max(0, kind() === "image" ? next.files.length - 1 : from));
    repaint = { image: images, video, document: paper }[kind()]?.(texts) || (() => null);
  }

  return {
    element,
    show,
    move: (by) => pick(at + by),
    at: () => at,
    print: () => led?.tell({ act: "print" }),
    end: () => ((turn += 1), end()),
  };
}
