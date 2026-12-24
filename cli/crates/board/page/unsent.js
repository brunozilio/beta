import { avatar } from "./avatar.js";
import { h } from "./dom.js";
import { t } from "./words.js";

const SERVER = "server";

function noteOf(entry) {
  if (entry.failed) {
    const act = (name, label, run) => h("button.link", { type: "button", "data-focus": `unsent:${name}:${entry.id}`, onclick: run }, label);
    return h("p.unsent-note.stop", { role: "alert" }, h("span", {}, t("Not sent")), act("again", t("Try again|verb"), entry.again), act("edit", t("Edit"), entry.edit));
  }
  return entry.slow ? h("p.unsent-note", { role: "status" }, t("Sending…")) : null;
}

export function unsentRow(entry, { me, people = [] } = {}) {
  const shots = entry.images.length ? h(`div.shots${entry.text ? "" : ".alone"}`, {}, entry.images.map((src) => h("img", { src, alt: t("Attached image") }))) : null;
  const bubble = h("div.bubble", {}, entry.text, shots);
  const by = me?.id && me.id !== SERVER && me.name ? avatar(me, { tag: "span.avatar", people, label: true }) : null;
  const node = h("div.unsent", {}, by ? h("div.bubble-row", {}, by, bubble) : bubble, noteOf(entry));
  node.dataset.item = `${entry.id}:0`;
  node.dataset.unsent = "";
  return node;
}
