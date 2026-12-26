import { api, attempt, mayOn, toast } from "./app.js";
import { allowedSaid, answersOf, pendingAsk, permissionInline, permissionMenu, questionCard } from "./asking.js";
import { offerFor } from "./rules.js";
import { adopted } from "./tasksync.js";

export function createAnswering({ id, view, current, root, update, paint, from = null }) {
  const asking = (card) => (card ? pendingAsk(card, from) : null);

  async function reply(ask, body) {
    view.feedback = "";
    const answered = await attempt(() => api("POST", `/api/cards/${id}/answer`, { asked: ask.asked, item: ask.id, ...body }));
    const card = current();
    adopted(card, answered);
    if (answered && ask.ask === "permission" && body.choice !== "instead") toast(allowedSaid(ask, body.choice));
  }

  function menuOf(card) {
    const ask = asking(card);
    if (ask?.ask !== "permission") return null;
    return { key: `ask-${ask.id || ask.asked}`, ask, choices: permissionMenu(ask) };
  }

  async function send(key, id, ask, body) {
    if (view.sending) return;
    view.sending = { key, id };
    update();
    try {
      await reply(ask, body);
    } finally {
      view.sending = null;
      update();
    }
  }

  const choose = (menu, choice) => send(menu.key, choice, menu.ask, { choice });
  const answer = (ask, how, body) => send(`ask-${ask.id || ask.asked}`, how, ask, body);
  const dismiss = (asked) => answer({ ...asking(current()), asked }, {}, { dismiss: true });
  const sent = (key) => (view.sending?.key === key ? view.sending.id : null);

  function questionOf(item) {
    const kept = (view.questions ||= {});
    const held = (kept[item.id || item.asked] ||= { picked: [], others: [] });
    const submit = () => answer(item, { submit: true }, { answers: answersOf(item, held.picked, held.others) });
    return questionCard(
      item,
      held.picked,
      held.others,
      (index, label, single) => {
        const chosen = (held.picked[index] ||= new Set());
        if (single) return answer(item, { label }, { answers: [[label]] });
        if (!item.questions[index].multi) chosen.clear();
        chosen.has(label) ? chosen.delete(label) : chosen.add(label);
        paint();
      },
      mayOn(current()).drive ? (index, text) => (held.others[index] = text) : null,
      submit,
      sent(`ask-${item.id || item.asked}`),
    );
  }

  function waiting(card) {
    const ask = asking(card);
    if (ask?.drawing) return null;
    if (ask?.ask === "question") return { key: `ask-${ask.id || ask.asked}`, body: questionOf(ask) };
    const menu = menuOf(card);
    if (!menu) return null;
    const busy = sent(menu.key) || "";
    const pick = (choice) => choose(menu, choice);
    return { key: menu.key, body: permissionInline(ask, root(), { busy, choose: pick, offer: offerFor(ask, card, { busy, choose: pick }) }) };
  }

  function pressed(key, card) {
    const menu = menuOf(card);
    const choice = menu?.choices.find((each) => each.key.toLowerCase() === key);
    if (!choice || !mayOn(card).approve) return false;
    choose(menu, choice.id);
    return true;
  }

  return { asking, menuOf, choose, dismiss, waiting, pressed };
}
