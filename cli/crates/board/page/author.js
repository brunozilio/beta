import { h } from "./dom.js";
import { kept } from "./setkit.js";
import { t } from "./words.js";

export function commitAuthor({ ask, learned, left }) {
  let known = { name: "", email: "" };
  let turn = Promise.resolve();
  const name = kept(t("Name on commits"), { autocomplete: "off", most: 64, save: (text) => save({ name: text }) });
  const email = kept(t("Email on commits"), { type: "email", autocomplete: "off", most: 254, save: (text) => save({ email: text }) });
  const field = ({ input }) => h("label.acc-field", {}, h("span", {}, input.getAttribute("aria-label")), input);
  const element = h("div.acc-author", { onfocusout: (event) => element.contains(event.relatedTarget) || left() }, field(name), field(email));

  function save(changed) {
    turn = turn.then(async () => {
      const told = await ask("PUT", "/api/github/author", { ...known, ...changed });
      if (!told) return false;
      learn(told.author);
      learned(told);
      return true;
    });
    return turn;
  }

  function learn(author) {
    if (!author) return;
    known = { name: author.name, email: author.email };
    name.learn(known.name);
    email.learn(known.email);
  }

  return { element, learn, writing: () => element.contains(document.activeElement) };
}
