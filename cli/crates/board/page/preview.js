import { h } from "./dom.js";
import { DRIVEN, DRIVER } from "./driver.js";

const POLICY = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; base-uri 'none'; form-action 'none'";
const headOf = (policy, led = "") => `<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${policy}"><meta http-equiv="x-dns-prefetch-control" content="off"><style>html,body{margin:0}</style>${led}</head><body>`;
const HEAD = headOf(POLICY);
const LED = headOf(`${POLICY}; script-src '${DRIVEN}'`, `<script>${DRIVER}</script>`);

let sizes = null;

function fitted(element) {
  sizes ||= new ResizeObserver((entries) => {
    for (const { target, contentRect } of entries) if (contentRect.width) target.style.setProperty("--scale", String(contentRect.width / Number(target.dataset.width)));
  });
  sizes.observe(element);
}

export function preview(html, { label, width = 1180, height = 740, driven = false }) {
  const frame = h("iframe", { sandbox: driven ? "allow-scripts allow-modals" : "", srcdoc: (driven ? LED : HEAD) + String(html), title: label, tabindex: "-1", inert: true, referrerpolicy: "no-referrer", style: { width: `${width}px`, height: `${height}px` } });
  const element = h("span.preview", { style: { aspectRatio: `${width} / ${height}` } }, frame);
  element.dataset.width = String(width);
  fitted(element);
  return element;
}

export function drive(element, heard = () => null) {
  const frame = element.querySelector("iframe");
  const waiting = [];
  let ready = false;
  const post = (said) => frame.contentWindow?.postMessage(said, "*");
  function listen(event) {
    if (!event.source || event.source !== frame.contentWindow) return;
    if (event.data?.ready) {
      ready = true;
      waiting.splice(0).forEach(post);
    } else heard(event.data || {});
  }
  window.addEventListener("message", listen);
  return { tell: (said) => (ready ? post(said) : waiting.push(said)), stop: () => window.removeEventListener("message", listen) };
}
