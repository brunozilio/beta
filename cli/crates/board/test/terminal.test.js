import assert from "node:assert/strict";
import { test } from "node:test";
import { createLog } from "../page/terminal.js";
import { fakeDom } from "./fakedom.js";

fakeDom();

const settled = () => new Promise((resolve) => setImmediate(resolve));

test("a line cut at the start of a piece stays out of sight until the piece before it comes", async () => {
  const whole = "one\n\u001b[31mtwo\u001b[0m\nthree\nfour";
  const cut = whole.indexOf("31m");
  const read = async (from) => {
    const at = from ?? cut;
    return { first: 0, from: at, end: whole.length, text: whole.slice(at) };
  };
  const log = createLog({ read, later: () => 1, cancel: () => {}, hidden: () => false });
  log.start();
  await settled();
  assert.equal(log.text(), "three\nfour");
  log.element.children[0].dispatchEvent(new Event("click"));
  await settled();
  assert.equal(log.text(), "one\ntwo\nthree\nfour");
  log.stop();
});
