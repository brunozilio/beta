import { h, replace } from "./dom.js";
import { whenOf } from "./figures.js";
import { brand } from "./brand.js";
import { glyph } from "./glyphs.js";
import { openBox } from "./lightbox.js";
import { spoke, t } from "./words.js";

const SIDES = { before: () => t("Before"), picked: () => t("Prototype"), after: () => t("After") };

export function picturesOf(cluster) {
  const all = [];
  cluster.captures.forEach((capture, index) => {
    for (const side of ["before", "picked", "after"]) if (capture[side]) all.push({ index, side, name: capture[side], caption: capture.caption || "" });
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
  const { panel, bar, show } = openBox({ label: t("Captured by {}", brand.title), move: (by) => ((shown = Math.min(Math.max(shown + by, 0), pictures.length - 1)), paint()) });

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
            pair.map((each) => h(`button.rv-tab${each === picture ? ".on" : ""}`, { type: "button", role: "tab", "aria-selected": String(each === picture), "data-keys": each === pair[0] ? "←" : each === pair.at(-1) ? "→" : null, onclick: () => ((shown = pictures.indexOf(each)), paint()) }, SIDES[each.side]())),
          )
        : null,
      picture.caption ? h("span.rv-box-caption", {}, picture.caption) : null,
      captured(at),
    );
  }

  paint();
  show();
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
          `div.rv-pair${["", ".alone", "", ".three"][mine.length]}`,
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
