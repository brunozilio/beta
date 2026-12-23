import assert from "node:assert/strict";
import { test } from "node:test";
import { fakeDom } from "./fakedom.js";

fakeDom();
let resized = null;
globalThis.ResizeObserver = class {
  constructor(heard) {
    resized = heard;
  }
  observe() {}
};
const { preview } = await import("../page/preview.js");

test("a preview is drawn only inside a frame that may do nothing and reach nothing", () => {
  const element = preview('<p onclick="x()">Hi</p><img src="https://a.test/x.png">', { label: "Table" });
  const [frame] = element.children;
  assert.equal(element.children.length, 1);
  assert.equal(frame.tagName, "IFRAME");
  assert.equal(frame.getAttribute("sandbox"), "");
  assert.equal(frame.getAttribute("title"), "Table");
  assert.equal(frame.getAttribute("tabindex"), "-1");
  assert.ok(!element.markup && !frame.markup);
  const page = frame.getAttribute("srcdoc");
  const policy = page.indexOf("Content-Security-Policy");
  assert.ok(policy > 0 && policy < page.indexOf("<p onclick"));
  for (const rule of ["default-src 'none'", "form-action 'none'", "base-uri 'none'", "img-src data:"]) assert.ok(page.includes(rule), rule);
  assert.ok(!/allow-|https:|'self'/.test(page.slice(0, page.indexOf("<body>"))));
});

test("it keeps the size it was drawn for and shrinks whole to the room it gets", () => {
  const element = preview("<p>Hi</p>", { label: "Post", width: 400, height: 500 });
  assert.equal(element.style.aspectRatio, "400 / 500");
  assert.equal(element.children[0].style.width, "400px");
  resized([{ target: element, contentRect: { width: 100 } }]);
  assert.equal(element.style["--scale"], "0.25");
});
