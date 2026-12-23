import { api, attempt, state, toast } from "./app.js";
import { allowedSaid, answersOf, pendingAsk, permissionInline, permissionMenu, questionCard } from "./asking.js";
import { offerFor } from "./rules.js";

export function createAnswering({ id, view, current, root, update, paint, from = null }) {
  const asking = (card) => (card ? pendingAsk(card, from) : null);

  async function reply(asked, body) {
    view.feedback = "";
    const ask = asking(current());
    const answered = await attempt(() => api("POST", `/api/cards/${id}/answer`, { asked, ...body }));
    const card = current();
    if (card && answered?.id === card.id) Object.assign(card, answered);
    if (answered && ask?.ask === "permission" && body.choice !== "instead") toast(allowedSaid(ask, body.choice));
  }

  function menuOf(card) {
    const ask = asking(card);
    if (ask?.ask !== "permission") return null;
    return { key: `ask-${ask.asked}`, ask, choices: permissionMenu(ask) };
  }

  async function choose(menu, choice) {
    if (view.sending) return;
    view.sending = { key: menu.key, id: choice };
    update();
    try {
      await reply(menu.ask.asked, { choice });
    } finally {
      view.sending = null;
      update();
    }
  }

  function questionOf(item) {
    const kept = (view.questions ||= {});
    const held = (kept[item.asked] ||= { picked: [], others: [] });
    const submit = () => reply(item.asked, { answers: answersOf(item, held.picked, held.others) });
    return questionCard(
      item,
      held.picked,
      held.others,
      (index, label, single) => {
        const chosen = (held.picked[index] ||= new Set());
        if (single) return reply(item.asked, { answers: [[label]] });
        if (!item.questions[index].multi) chosen.clear();
        chosen.has(label) ? chosen.delete(label) : chosen.add(label);
        paint();
      },
      state.may.drive ? (index, text) => (held.others[index] = text) : null,
      submit,
    );
  }

  function waiting(card) {
    const ask = asking(card);
    if (ask?.drawing) return null;
    if (ask?.ask === "question") return { key: `ask-${ask.asked}`, body: questionOf(ask) };
    const menu = menuOf(card);
    if (!menu) return null;
    const busy = view.sending?.key === menu.key ? view.sending.id : "";
    const send = (choice) => choose(menu, choice);
    return { key: menu.key, body: permissionInline(ask, root(), { busy, choose: send, offer: offerFor(ask, card, { busy, choose: send }) }) };
  }

  function pressed(key, card) {
    const menu = menuOf(card);
    const choice = menu?.choices.find((each) => each.key.toLowerCase() === key);
    if (!choice || !state.may.approve) return false;
    choose(menu, choice.id);
    return true;
  }

  return { asking, menuOf, choose, reply, waiting, pressed };
}
