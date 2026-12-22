import assert from "node:assert/strict";
import { test } from "node:test";
import { createLive } from "../page/live.js";

function bench(items = []) {
  const card = { id: "c", state: "running", items, added: 0, removed: 0 };
  let clock = 0;
  let next = 1;
  const timers = new Map();
  const loads = [];
  const held = { took: 0, hidden: false };
  const live = createLive({
    card: () => card,
    hidden: () => held.hidden,
    now: () => clock,
    later: (run, wait) => (timers.set(next, { run, at: clock + wait }), next++),
    cancel: (id) => timers.delete(id),
    load: async () => {
      loads.push(clock);
      clock += held.took;
    },
  });
  async function pass(ms) {
    const end = clock + ms;
    for (;;) {
      const due = [...timers].filter(([, timer]) => timer.at <= end).sort((a, b) => a[1].at - b[1].at)[0];
      if (!due) break;
      timers.delete(due[0]);
      clock = Math.max(clock, due[1].at);
      await due[1].run();
      await null;
    }
    clock = Math.max(clock, end);
  }
  return { card, live, loads, held, timers, pass };
}
const tool = (id, name, status = "done") => ({ id, kind: "tool", name, status });

test("the changes are read again when an edit or a command ends, though no new item came", async () => {
  const { card, live, loads, pass } = bench([tool("e", "Edit", "running")]);
  live.heard(true);
  await pass(5000);
  assert.deepEqual(loads, []);
  card.items[0].status = "done";
  live.heard();
  await pass(1000);
  assert.deepEqual(loads, [5700]);
  card.items.push(tool("r", "Read"), tool("g", "Grep"));
  live.heard();
  await pass(60000);
  assert.equal(loads.length, 1);
});

test("many edits in a row are read a few times and the last one is never missed", async () => {
  const { card, live, loads, pass } = bench();
  live.heard(true);
  for (let at = 0; at < 100; at += 1) {
    card.items.push(tool(`e${at}`, "Edit"));
    live.heard();
    await pass(100);
  }
  assert.ok(loads.length <= 5, String(loads));
  await pass(5000);
  assert.ok(loads.at(-1) >= 9900);
});

test("a slow reading spaces the next ones", async () => {
  const { card, live, loads, held, pass } = bench();
  held.took = 1000;
  live.heard(true);
  for (let at = 0; at < 3; at += 1) {
    card.items.push(tool(`b${at}`, "Bash"));
    live.heard();
    await pass(3000);
  }
  await pass(20000);
  assert.equal(loads.length, 2);
  assert.ok(loads[1] - loads[0] >= 11000);
});

test("while a subagent works its changes are looked at now and then, and never on a hidden page or once left", async () => {
  const { live, loads, held, timers, card, pass } = bench([{ id: "a", kind: "agent", status: "running" }]);
  live.heard(true);
  await pass(31000);
  assert.equal(loads.length, 2);
  held.hidden = true;
  await pass(60000);
  assert.equal(loads.length, 2);
  held.hidden = false;
  live.heard();
  await pass(1000);
  assert.equal(loads.length, 3);
  live.stop();
  assert.equal(timers.size, 0);
  card.state = "idle";
  live.heard(true);
  await pass(60000);
  assert.equal(loads.length, 3);
});
