import { h, replace } from "./dom.js";
import { language, t } from "./words.js";
import { STAGES } from "./cardview.js";
import { broken, meter, waitingLines } from "./setkit.js";

const WAIT = 5000;
const GIGA = 1024 ** 3;
const MEGA = 1024 ** 2;
const WIDE = 300;
const HIGH = 56;
const EDGE = 3;

export function sized(bytes) {
  const [amount, unit] = bytes >= GIGA ? [bytes / GIGA, "gigabyte"] : [bytes / MEGA, "megabyte"];
  const digits = amount >= 100 || unit === "megabyte" ? 0 : 1;
  return new Intl.NumberFormat(language(), { style: "unit", unit, maximumFractionDigits: digits }).format(amount);
}

export function parted(share) {
  return new Intl.NumberFormat(language(), { style: "percent", maximumFractionDigits: 0 }).format((Number(share) || 0) / 100);
}

export function shareOf(amount) {
  return amount?.total ? (amount.used / amount.total) * 100 : 0;
}

export function pointsOf(history, name) {
  return (history || []).filter((point) => typeof point[name] === "number").map((point) => ({ at: point.at, share: Math.max(0, Math.min(100, point[name])) }));
}

export function traced(points) {
  const first = points[0]?.at || 0;
  const span = Math.max(1, (points.at(-1)?.at || 0) - first);
  return points.map(({ at, share }, index) => `${index ? "L" : "M"}${(((at - first) / span) * WIDE).toFixed(1)} ${(HIGH - EDGE - (share / 100) * (HIGH - EDGE * 2)).toFixed(1)}`).join("");
}

export function nearest(points, part) {
  const first = points[0].at;
  const wanted = first + Math.max(0, Math.min(1, part)) * (points.at(-1).at - first);
  return points.reduce((best, point, index) => (Math.abs(point.at - wanted) < Math.abs(points[best].at - wanted) ? index : best), 0);
}

function agoSaid(at, now) {
  const minutes = Math.round((now - at) / 60000);
  return minutes < 1 ? t("now") : t("{} min ago", minutes);
}

function chart(points, name, held) {
  if (points.length < 2) return h("div.us-line");
  const shares = points.map((point) => point.share);
  const box = h("div.us-line", { tabindex: "0", role: "img", "data-keep": `line:${name}`, "aria-label": t("{} in the last hour: {} to {}", name, parted(Math.min(...shares)), parted(Math.max(...shares))) });
  const path = traced(points);
  box.innerHTML = `<svg viewBox="0 0 ${WIDE} ${HIGH}" preserveAspectRatio="none" aria-hidden="true"><path class="area" d="${path}L${WIDE} ${HIGH}L0 ${HIGH}Z"/><path class="stroke" d="${path}" vector-effect="non-scaling-stroke"/></svg>`;
  const rule = h("i", { hidden: true });
  const tip = h("b", { hidden: true });
  box.append(rule, tip);
  const span = points.at(-1).at - points[0].at || 1;
  const show = (index) => {
    held.at = Math.max(0, Math.min(points.length - 1, index));
    const point = points[held.at];
    const part = (point.at - points[0].at) / span;
    for (const each of [rule, tip]) {
      each.hidden = false;
      each.style.left = `${part * 100}%`;
    }
    tip.classList.toggle("end", part > 0.5);
    tip.textContent = `${parted(point.share)} · ${agoSaid(point.at, Date.now())}`;
  };
  const hide = () => {
    held.at = null;
    rule.hidden = tip.hidden = true;
  };
  box.addEventListener("pointermove", (event) => {
    const edges = box.getBoundingClientRect();
    show(nearest(points, (event.clientX - edges.left) / edges.width));
  });
  box.addEventListener("pointerleave", hide);
  box.addEventListener("blur", hide);
  box.addEventListener("focus", () => show(held.at ?? points.length - 1));
  box.addEventListener("keydown", (event) => {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!by) return;
    event.preventDefault();
    show((held.at ?? points.length - 1) + by);
  });
  if (held.at !== null) show(held.at);
  return box;
}

function stat(name, { value, of, problem, unread }, below) {
  return h("div.us-stat", {}, h("span", {}, name), problem ? h("p.set-quiet", { "data-tip": problem }, unread) : [h("strong", {}, value, h("small", {}, of)), below]);
}

function row(name, note, each) {
  return h("li.set-item", {}, h("div.set-line", {}, h("span.set-two", {}, h("strong", {}, name), note ? h("small", {}, note) : null), h("span.us-num", {}, sized(each.memory)), h("span.us-num.dim", {}, parted(each.processor))));
}

function listed(name, rows) {
  if (!rows.length) return null;
  return [h("div.us-cols", {}, h("h3", {}, name), h("span.us-num", { "aria-hidden": "true" }, t("Memory|server")), h("span.us-num", { "aria-hidden": "true" }, t("CPU"))), h("ul.set-list", { "aria-label": name }, rows)];
}

export function usagePart({ api }) {
  const body = h("div", {}, waitingLines(3));
  const held = { memory: { at: null }, processor: { at: null } };
  let timer = 0;
  let gone = false;
  let shown = false;

  const stage = (column) => STAGES.find((each) => each.id === column)?.name() || "";

  function paint(told) {
    const { memory, processor, disk, history } = told;
    const focused = document.activeElement?.closest?.(".us-line")?.dataset.keep;
    replace(
      body,
      h(
        "div.us-stats",
        {},
        stat(t("Memory|server"), { value: sized(memory.used || 0), of: t("of {}", sized(memory.total || 0)), problem: memory.problem, unread: t("Memory could not be read") }, chart(pointsOf(history, "memory"), t("Memory|server"), held.memory)),
        stat(t("Processor"), { value: processor.share === null ? "–" : parted(processor.share), of: t("of {} cores", processor.cores), problem: processor.problem, unread: t("Processor could not be read") }, chart(pointsOf(history, "processor"), t("Processor"), held.processor)),
        stat(t("Disk"), { value: sized(disk.used || 0), of: t("of {}", sized(disk.total || 0)), problem: disk.problem, unread: t("Disk could not be read") }, h("div.us-disk", {}, meter(shareOf(disk)), disk.low ? h("p.set-quiet", { role: "status" }, t("Tasks wait for disk space")) : null)),
      ),
      told.containers?.problem ? h("p.set-quiet.us-none", { "data-tip": told.containers.problem }, t("Containers could not be read")) : null,
      listed(t("Tasks"), told.tasks.map((each) => row(each.title, stage(each.column), each))),
      listed(t("Other services"), told.others.map((each) => row(each.name, "", each))),
    );
    if (focused) body.querySelector(`[data-keep="${CSS.escape(focused)}"]`)?.focus({ preventScroll: true });
  }

  async function load() {
    clearTimeout(timer);
    if (gone) return;
    if (!document.hidden) {
      const told = await api("GET", "/api/server/usage").then((value) => ({ value }), (error) => ({ problem: error.message || String(error) }));
      if (gone) return;
      if (told.value) {
        shown = true;
        paint(told.value);
      } else if (!shown) return void replace(body, broken(told.problem, load));
    }
    timer = setTimeout(load, WAIT);
  }

  load();
  return {
    element: h("section", { "aria-label": t("Use now") }, h("h2.set-part", {}, t("Use now")), body),
    destroy: () => {
      gone = true;
      clearTimeout(timer);
    },
  };
}
