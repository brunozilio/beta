import assert from "node:assert/strict";
import { test } from "node:test";
import { openMenu } from "../page/menu.js";
import { element, fakeDom, press } from "./fakedom.js";

function phone(width = 390) {
  const body = fakeDom();
  window.innerWidth = width;
  const view = Object.assign(new EventTarget(), { height: 800, offsetTop: 0 });
  window.visualViewport = view;
  const anchor = element();
  body.append(anchor);
  return { body, anchor, view };
}

const groups = [{ items: ["Opus", "Sonnet"].map((label) => ({ label, run() {} })) }];
const open = (anchor, more = {}) => openMenu({ anchor, label: "Model", groups, ...more });
const sheets = (body) => body.querySelectorAll(".sheet").length;
const pointer = (target, type, clientY = 0) => target.dispatchEvent(Object.assign(new Event(type), { clientY }));

test("on a phone a menu is a sheet with its title over a scrim, and the filter waits for a tap", () => {
  const { body, anchor } = phone();
  open(anchor, { search: true, title: "Model · Main" });
  assert.equal(sheets(body), 1);
  assert.equal(body.querySelectorAll(".sheet-scrim").length, 1);
  assert.equal(body.querySelector(".sheet-title").textContent, "Model · Main");
  assert.ok(body.querySelector(".sel-input"));
  assert.ok(document.activeElement.matches(".sel-list"));
});

test("the keyboard resizes the window without closing the sheet, which stays above it", () => {
  const { body, anchor, view } = phone();
  open(anchor, { search: true });
  view.height = 500;
  view.dispatchEvent(new Event("resize"));
  window.dispatchEvent(new Event("resize"));
  const box = body.querySelector(".sheet");
  assert.equal(box.style["--sheet-under"], "300px");
  assert.equal(box.style["--sheet-view"], "500px");
  window.innerWidth = 900;
  window.dispatchEvent(new Event("resize"));
  assert.equal(sheets(body), 0);
  assert.equal(body.querySelectorAll(".sheet-scrim").length, 0);
});

test("the scrim, the close button, a drag down and going back each close a sheet, the top one alone", () => {
  const { body, anchor } = phone();
  open(anchor);
  const over = () => {
    const inner = element();
    body.querySelector(".sheet").append(inner);
    open(inner);
    assert.equal(sheets(body), 2);
  };
  const last = (selector) => body.querySelectorAll(selector).at(-1);
  over();
  pointer(window, "pointerdown");
  assert.equal(sheets(body), 2);
  last(".sheet-scrim").click();
  assert.equal(sheets(body), 1);
  over();
  last(".sheet-close").click();
  assert.equal(sheets(body), 1);
  over();
  const bar = last(".sheet-bar");
  pointer(bar, "pointerdown", 100);
  pointer(bar, "pointermove", 140);
  assert.equal(last(".sheet").style.transform, "translateY(40px)");
  pointer(bar, "pointerup", 140);
  assert.equal(sheets(body), 2);
  pointer(bar, "pointerdown", 100);
  pointer(bar, "pointerup", 260);
  assert.equal(sheets(body), 1);
  press(body.querySelector(".sheet"), "Escape");
  assert.equal(sheets(body), 0);
  open(anchor);
  window.dispatchEvent(new Event("popstate"));
  assert.equal(sheets(body), 0);
});

test("a wider window keeps the menu beside its button", () => {
  const { body, anchor } = phone(1280);
  open(anchor);
  assert.equal(sheets(body), 0);
  assert.equal(body.querySelectorAll(".sheet-scrim").length, 0);
  assert.ok(body.querySelector(".sel").style.left);
});
