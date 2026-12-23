import { h } from "./dom.js";

const POLICY = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; base-uri 'none'; form-action 'none'";
const HEAD = `<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${POLICY}"><meta http-equiv="x-dns-prefetch-control" content="off"><style>html,body{margin:0}</style></head><body>`;

let sizes = null;

function fitted(element) {
  sizes ||= new ResizeObserver((entries) => {
    for (const { target, contentRect } of entries) if (contentRect.width) target.style.setProperty("--scale", String(contentRect.width / Number(target.dataset.width)));
  });
  sizes.observe(element);
}

export function preview(html, { label, width = 1180, height = 740 }) {
  const frame = h("iframe", { sandbox: "", srcdoc: HEAD + String(html), title: label, tabindex: "-1", inert: true, referrerpolicy: "no-referrer", style: { width: `${width}px`, height: `${height}px` } });
  const element = h("span.preview", { style: { aspectRatio: `${width} / ${height}` } }, frame);
  element.dataset.width = String(width);
  fitted(element);
  return element;
}
