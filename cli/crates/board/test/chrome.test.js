import assert from "node:assert/strict";
import { test } from "node:test";
import { chromeGuide, chromeRows, guidingNow } from "../page/chrome.js";

const chrome = (outdated = false) => ({ name: "Chrome on Mac", outdated });
const seen = (fields = {}) => ({ allowed: true, installed: true, paused: false, browsers: [], ...fields });

test("a server that lends no browser offers nothing to press", () => {
  assert.deepEqual(chromeRows({ allowed: false }, ""), { off: true, rows: [], actions: [] });
});

test("the browser is installed, disconnected and connected again from its row", () => {
  assert.deepEqual(chromeRows(seen({ installed: false }), "").actions, ["install"]);
  assert.deepEqual(chromeRows(seen(), "install").actions, []);
  assert.deepEqual(chromeRows(seen({ browsers: [chrome()] }), "").actions, ["disconnect"]);
  assert.deepEqual(chromeRows(seen({ paused: true }), "").actions, ["reconnect"]);
});

test("an extension of an older build offers its update", () => {
  const { rows, actions } = chromeRows(seen({ browsers: [chrome(true)] }), "");
  assert.equal(rows[0].outdated, true);
  assert.deepEqual(actions, ["update", "disconnect"]);
});

test("the steps end by themselves once the browser is there, or there with the new build", () => {
  assert.equal(guidingNow("install", seen()), "install");
  assert.equal(guidingNow("install", seen({ browsers: [chrome()] })), "");
  assert.equal(guidingNow("update", seen({ browsers: [chrome(true)] })), "update");
  assert.equal(guidingNow("update", seen({ browsers: [chrome()] })), "");
});

test("the folder on this computer is a step only when the server names one", () => {
  assert.equal(chromeGuide("", seen()).length, 0);
  assert.equal(chromeGuide("install", seen()).length, 4);
  assert.equal(chromeGuide("install", seen({ folder: "/h/browser/extension" })).at(-1).copy, "/h/browser/extension");
});
