import { copyButton } from "./diffblock.js";
import { ago, h, icon, replace, toast } from "./dom.js";
import { filmed, films, png, sizeOf } from "./filming.js";
import { glyph } from "./glyphs.js";
import { openBox } from "./lightbox.js";
import { roundsOf } from "./made.js";
import { toggleMenu } from "./menu.js";
import { addressOf, endingOf, isDrawn, isFilm, textOf } from "./pieces.js";
import { fileName, saved } from "./saving.js";
import { createViewer } from "./viewer.js";
import { t } from "./words.js";

const LABELS = { png: () => t("Download PNG"), mp4: () => t("Download MP4"), pdf: () => t("Save as PDF"), file: () => t("Download") };

async function wayOf(id, round, at) {
  if (round.kind === "document") return "pdf";
  if (round.kind === "image") return isDrawn(round.files[at] || round.files[0]) ? "png" : "file";
  if (round.files.some(isFilm)) return "file";
  return (await films(sizeOf(await textOf(id, round.files[0])))) ? "mp4" : "";
}

export function createPiece({ id }) {
  const label = h("h2.changes-label", {}, t("Result"));
  const versions = h("button.piece-versions", { type: "button", "aria-haspopup": "menu", "aria-expanded": "false", hidden: true, onclick: () => choose() });
  const get = h("button.icon-btn", { type: "button", hidden: true, "data-side": "top", onclick: () => take() });
  const large = h("button.icon-btn", { type: "button", "aria-label": t("Enlarge"), "data-tip": t("Enlarge"), "data-side": "top", onclick: () => enlarge() }, glyph("expand"));
  const caption = h("p.piece-caption");
  const copied = copyButton(() => shown?.caption || "");
  const said = h("div.piece-said", { hidden: true }, caption, copied);
  const viewer = createViewer({ id, onOpen: () => enlarge() });
  const element = h("section.piece", { "aria-label": t("Result") }, h("div.changes-head", {}, label, versions, h("span.piece-tools", {}, get, large)), viewer.element, said);
  let rounds = [];
  let shown = null;
  let title = "";
  let way = "";
  let making = false;
  let gone = false;

  function paint() {
    const at = rounds.indexOf(shown);
    label.hidden = rounds.length > 1;
    versions.hidden = rounds.length < 2;
    replace(versions, t("Version {}", at + 1), icon("down"));
    said.hidden = !shown.caption;
    caption.textContent = shown.caption || "";
    offer();
  }

  function offer() {
    get.hidden = !way;
    if (!way || making) return;
    get.setAttribute("aria-label", LABELS[way]());
    get.dataset.tip = LABELS[way]();
    replace(get, icon("save"));
  }

  async function turn(round) {
    shown = round;
    way = "";
    paint();
    await viewer.show(round).catch(() => toast(t("Couldn't load the result"), true));
    const found = await wayOf(id, round, 0).catch(() => "");
    if (gone || shown !== round) return;
    way = found;
    offer();
  }

  function choose() {
    const items = rounds.map((round, at) => ({ label: t("Version {}", at + 1), side: ago(round.at), on: round === shown, run: () => turn(round) }));
    toggleMenu({ anchor: versions, label: t("Versions"), groups: [{ items: items.reverse() }] });
  }

  function enlarge() {
    const big = createViewer({ id });
    const box = openBox({ label: t("Result"), move: big.move, gone: big.end });
    box.panel.classList.add("piece-large");
    box.panel.append(big.element);
    box.show();
    big.show(shown, viewer.at());
  }

  async function film(round) {
    const texts = await Promise.all(round.files.map((file) => textOf(id, file)));
    const scenes = round.files.map((file, at) => ({ svg: texts[at], seconds: Number(file.seconds) || 1 }));
    return filmed(scenes, { onStep: (part) => replace(get, h("span.piece-part", {}, `${Math.floor(part * 100)}%`)), stopped: () => gone });
  }

  async function made(round) {
    const file = round.files[Math.min(viewer.at(), round.files.length - 1)];
    if (round.kind === "image" && isDrawn(file)) return [await png(await textOf(id, file)), "png"];
    if (way === "mp4") return [await film(round), "mp4"];
    const kept = round.files.find(isFilm) || file;
    return [await fetch(addressOf(id, kept)).then((answer) => answer.blob()), endingOf(kept)];
  }

  async function take() {
    if (making) return;
    if (way === "pdf") return viewer.print();
    making = true;
    get.setAttribute("aria-busy", "true");
    try {
      const [blob, ending] = await made(shown);
      if (blob) saved(blob, fileName(title, ending));
    } catch {
      toast(t("Couldn't make the file"), true);
    }
    making = false;
    get.removeAttribute("aria-busy");
    offer();
  }

  function update(card) {
    title = card.title;
    const found = roundsOf(card);
    if (found.length === rounds.length && found.at(-1)?.at === rounds.at(-1)?.at) return;
    const kept = found.find((round) => round.at === shown?.at);
    const latest = !kept || shown === rounds.at(-1);
    rounds = found;
    turn(latest ? found.at(-1) : kept);
  }

  return { element, update, end: () => ((gone = true), viewer.end()) };
}
