import { inboxNow } from "./marks.js";
import { asked, countOn, newsOf, readAlerts } from "./alertnews.js";
import { open, state } from "./app.js";
import { brand, LOGO } from "./brand.js";
import { metaOf } from "./inboxitem.js";
import { t } from "./words.js";

let known = null;

const away = () => document.hidden || !document.hasFocus();

export function chime() {
  try {
    const audio = new AudioContext();
    const gain = audio.createGain();
    gain.connect(audio.destination);
    gain.gain.setValueAtTime(0.06, audio.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.0001, audio.currentTime + 0.5);
    [660, 880].forEach((pitch, at) => {
      const note = audio.createOscillator();
      note.frequency.value = pitch;
      note.connect(gain);
      note.start(audio.currentTime + at * 0.14);
      note.stop(audio.currentTime + at * 0.14 + 0.3);
    });
    setTimeout(() => audio.close(), 1000);
  } catch {
    return false;
  }
  return true;
}

const TITLES = { turn: () => t("It is your turn"), fail: () => t("A task failed"), done: () => t("Task delivered") };

export function notify({ kind, title, said, key, task }) {
  if (asked() !== "granted") return false;
  try {
    const shown = new Notification(TITLES[kind](), { body: [title, said].filter(Boolean).join(": "), icon: LOGO, tag: key });
    shown.onclick = () => {
      window.focus();
      if (task) open({ name: "card", id: task });
      shown.close();
    };
  } catch {
    return false;
  }
  return true;
}

export function watchAlerts() {
  const now = inboxNow();
  const wanted = readAlerts();
  const waits = now.open.length;
  const title = `${countOn(wanted, waits) ? `(${waits}) ` : ""}${brand.title}`;
  if (brand.title && document.title !== title) document.title = title;
  if (!now.ready || !state.ready) return;
  const { news, seen } = newsOf(known, { items: now.open, cards: state.cards, me: state.me.id });
  known = seen;
  const told = away() ? news.filter((each) => wanted[each.kind]) : [];
  if (!told.length) return;
  if (wanted.notify) for (const each of told.slice(0, 3)) notify({ ...each, title: each.card.title, said: each.item ? metaOf(each.item) : "", task: each.card.id });
  if (wanted.sound) chime();
}
