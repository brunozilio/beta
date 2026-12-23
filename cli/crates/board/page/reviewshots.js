import { h, icon, replace } from "./dom.js";
import { whenOf } from "./figures.js";
import { brand } from "./brand.js";
import { glyph } from "./glyphs.js";
import { spoke, t } from "./words.js";

const SIDES = { before: () => t("Before"), after: () => t("After") };

export function picturesOf(cluster) {
  const all = [];
  cluster.captures.forEach((capture, index) => {
    for (const side of ["before", "after"]) if (capture[side]) all.push({ index, side, name: capture[side], caption: capture.caption || "" });
  });
  return all;
}

export const isVideo = (name) => /\.(mp4|webm)$/i.test(name);

export function sourceOf(id, name) {
  return spoke(`/api/cards/${id}/image?name=${encodeURIComponent(name)}`);
}

function captured(at) {
  return h("p.rv-capture", {}, glyph("camera", 14), t("Captured by {}", brand.title), at ? h("time", { datetime: new Date(at).toISOString() }, whenOf(at)) : null);
}

function media(id, { name, side }, playing) {
  const src = sourceOf(id, name);
  if (!isVideo(name)) return h("img", { src, alt: SIDES[side](), loading: "lazy", decoding: "async" });
  if (playing) return h("video", { src, "aria-label": SIDES[side](), playsinline: true, controls: true, autoplay: true });
  return h("video", { src: `${src}#t=0.001`, "aria-label": SIDES[side](), playsinline: true, preload: "metadata", muted: true, tabindex: "-1" });
}

function frame(id, picture, playing = false) {
  return h(
    "figure.rv-shot-frame",
    {},
    h("div.rv-screen-bar", { "aria-hidden": "true" }, h("i"), h("i"), h("i"), h("span.rv-screen-url")),
    media(id, picture, playing),
    h("figcaption.rv-shot-name", {}, SIDES[picture.side]()),
  );
}

function lightbox(id, pictures, at, start) {
  let shown = start;
  const before = document.activeElement;
  const panel = h("div.rv-box-panel");
  const bar = h("div.rv-box-bar");
  const close = h("button.icon-btn.rv-box-close", { type: "button", "aria-label": t("Close"), "data-tip": t("Close"), "data-keys": "Esc", onclick: () => shut() }, icon("x"));
  const box = h("div.rv-box", { role: "dialog", "aria-modal": "true", "aria-label": t("Captured by {}", brand.title) }, close, panel, bar);
  box.addEventListener("pointerdown", (event) => event.target === box && shut());

  function paint() {
    const picture = pictures[shown];
    const pair = pictures.filter((each) => each.index === picture.index);
    replace(panel, frame(id, picture, true));
    replace(
      bar,
      pair.length > 1
        ? h(
            "div.rv-tabs",
            { role: "tablist", "aria-label": t("Capture") },
            pair.map((each) => h(`button.rv-tab${each === picture ? ".on" : ""}`, { type: "button", role: "tab", "aria-selected": String(each === picture), "data-keys": each.side === "before" ? "←" : "→", onclick: () => ((shown = pictures.indexOf(each)), paint()) }, SIDES[each.side]())),
          )
        : null,
      picture.caption ? h("span.rv-box-caption", {}, picture.caption) : null,
      captured(at),
    );
  }

  function key(event) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const moves = { ArrowLeft: -1, ArrowRight: 1 };
    if (moves[event.key] && document.activeElement?.tagName === "VIDEO") return;
    if (event.key === "Escape") shut();
    else if (moves[event.key]) shown = Math.min(Math.max(shown + moves[event.key], 0), pictures.length - 1), paint();
    else if (event.key === "Tab") {
      const stops = [...box.querySelectorAll("button, video")];
      const edge = event.shiftKey ? stops[0] : stops[stops.length - 1];
      if (document.activeElement !== edge && box.contains(document.activeElement)) return;
      stops[event.shiftKey ? stops.length - 1 : 0].focus();
    } else return;
    event.preventDefault();
    event.stopPropagation();
  }

  function shut() {
    window.removeEventListener("keydown", key, true);
    box.remove();
    if (before?.isConnected) before.focus({ preventScroll: true });
  }

  window.addEventListener("keydown", key, true);
  paint();
  document.body.append(box);
  close.focus();
}

export function shotsView(id, cluster, at) {
  const pictures = picturesOf(cluster);
  const open = (picture) => lightbox(id, pictures, at, pictures.indexOf(picture));
  return h(
    "div.rv-shots",
    {},
    captured(at),
    cluster.captures.map((capture, index) => {
      const mine = pictures.filter((picture) => picture.index === index);
      return h(
        "section.rv-shot-group",
        {},
        capture.caption ? h("h3.rv-shot-title", {}, capture.caption) : null,
        h(
          `div.rv-pair${mine.length > 1 ? "" : ".alone"}`,
          {},
          mine.map((picture) =>
            h(
              "div.rv-shot",
              {},
              frame(id, picture),
              h(`button.rv-shot-open${isVideo(picture.name) ? ".film" : ""}`, { type: "button", "aria-label": t("Open {} larger", SIDES[picture.side]()), onclick: () => open(picture) }, h("span", {}, glyph(isVideo(picture.name) ? "play" : "expand", 14))),
            ),
          ),
        ),
      );
    }),
  );
}
