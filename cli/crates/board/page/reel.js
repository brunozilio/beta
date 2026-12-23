import { h, replace } from "./dom.js";
import { canvasOf } from "./filming.js";
import { glyph } from "./glyphs.js";
import { nameOf } from "./pieces.js";
import { drive } from "./preview.js";
import { t } from "./words.js";

const RESTS = 0.6;

export function createReel(files, texts) {
  const scenes = files.map((file, at) => {
    const element = canvasOf(texts[at], { label: nameOf("video", file, at), driven: true });
    return { element, led: drive(element), seconds: Number(file.seconds) || 1 };
  });
  const toggle = h("button.icon-btn.piece-play", { type: "button", onclick: () => (timer ? pause() : play()) });
  const names = files.map((file, at) => h("button.piece-scene", { type: "button", style: { flexGrow: String(scenes[at].seconds) }, onclick: () => pick(at) }, h("span", {}, nameOf("video", file, at))));
  const cover = h("button.piece-open", { type: "button", tabindex: "-1", "aria-hidden": "true", onclick: () => toggle.click() });
  const stage = h("div.piece-reel", {}, scenes.map((scene) => scene.element), cover);
  const strip = h("div.piece-time", {}, toggle, h("div.piece-scenes", { role: "group", "aria-label": t("Scenes") }, names));
  let at = 0;
  let held = null;
  let begun = 0;
  let timer = 0;

  function paint() {
    scenes.forEach((scene, index) => scene.element.classList.toggle("on", index === at));
    names.forEach((name, index) => name.setAttribute("aria-pressed", String(index === at)));
    const label = timer ? t("Pause") : t("Play");
    toggle.setAttribute("aria-label", label);
    toggle.dataset.tip = label;
    replace(toggle, glyph(timer ? "pause" : "play"));
  }

  function rest(index) {
    at = index;
    held = null;
    scenes[at].led.tell({ act: "seek", at: scenes[at].seconds * 1000 * RESTS });
  }

  function run(from) {
    const { led, seconds } = scenes[at];
    begun = performance.now() - from;
    led.tell({ act: "play", at: from });
    clearTimeout(timer);
    timer = setTimeout(over, Math.max(0, seconds * 1000 - from));
    paint();
  }

  function over() {
    const next = at + 1;
    if (next < scenes.length) return (at = next), run(0);
    timer = 0;
    rest(0);
    paint();
  }

  const play = () => run(held ?? 0);

  function pause() {
    clearTimeout(timer);
    timer = 0;
    held = performance.now() - begun;
    scenes[at].led.tell({ act: "seek", at: held });
    paint();
  }

  function pick(index) {
    const playing = Boolean(timer);
    clearTimeout(timer);
    timer = 0;
    at = index;
    held = null;
    if (playing) return run(0);
    rest(index);
    paint();
  }

  scenes.forEach((_, index) => rest(scenes.length - 1 - index));
  paint();
  return {
    stage,
    strip,
    end: () => {
      clearTimeout(timer);
      scenes.forEach((scene) => scene.led.stop());
    },
  };
}
