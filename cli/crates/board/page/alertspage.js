import { asked, keepAlert, readAlerts } from "./alertnews.js";
import { chime, notify, watchAlerts } from "./alerts.js";
import { state } from "./app.js";
import { brand } from "./brand.js";
import { h, replace } from "./dom.js";
import { inboxNow } from "./marks.js";
import { toggle } from "./permissions.js";
import { pageHead, repaint, savedMark } from "./setkit.js";
import { t } from "./words.js";

const NOTES = { granted: () => t("On in this browser"), default: () => t("The browser will ask"), denied: () => t("Blocked in the browser"), none: () => t("This browser cannot notify") };

export function mountAlerts(box, ctx) {
  const saved = savedMark();
  const when = h("ul.set-list");
  const how = h("ul.set-list");
  const test = h("button.btn", { type: "button", onclick: tried }, t("Send a test"));

  function row(name, label, note = "", busy = false) {
    const on = readAlerts()[name] && !busy;
    return toggle({ id: name, name: label, note, on, busy }, (next) => change(name, next));
  }

  async function change(name, on) {
    if (name === "notify" && on && asked() === "default") await Notification.requestPermission();
    keepAlert(name, name === "notify" ? on && asked() === "granted" : on);
    if (name === "sound" && on) chime();
    watchAlerts();
    saved.say();
    paint();
  }

  function tried() {
    const wanted = readAlerts();
    const shown = wanted.notify && notify({ kind: "turn", title: state.cards[0]?.title || brand.title, said: "", key: "test", task: "" });
    if (wanted.sound) chime();
    if (!shown && !wanted.sound) ctx.toast(t("Turn on the notification or the sound"));
  }

  function paint() {
    const waits = inboxNow().open.length;
    repaint(when, () => replace(when, row("turn", t("It is my turn"), t("Plan, question, permission or review")), row("fail", t("A task fails")), row("done", t("A task is delivered"))));
    repaint(how, () => replace(how, row("notify", t("Browser notification"), NOTES[asked()](), ["denied", "none"].includes(asked())), row("sound", t("Sound")), row("count", t("Count on the tab"), readAlerts().count && waits ? `(${waits}) ${brand.title}` : brand.title)));
  }

  const part = (name, body) => h("section", { "aria-label": name }, h("h2.set-part", {}, name), body);
  paint();
  replace(box, pageHead(t("Alerts"), ctx.back, saved.element), part(t("Alert when"), when), part(t("How"), how), h("div.al-test", {}, test));
  let shown = inboxNow().open.length;
  return {
    update: () => {
      if (shown === inboxNow().open.length) return;
      shown = inboxNow().open.length;
      paint();
    },
  };
}
