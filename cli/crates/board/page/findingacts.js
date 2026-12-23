import { api, toast } from "./app.js";
import { many, t } from "./words.js";

export function findingActs({ id, act, count }) {
  const send = (body) => () => api("POST", `/api/cards/${id}/finding`, body);
  const sent = (all) => () => many("{} note sent to the agent", "{} notes sent to the agent", all);
  const run = (finding, name, text = "") => {
    const told = {
      fix: sent(1),
      ignore: () => void toast(t("Ignored"), { action: { label: t("Undo"), run: () => run(finding, "restore") } }),
      restore: () => "",
      reply: () => "",
    };
    return act(`opinion:${name}`, send({ finding: finding.id, act: name, ...(name === "reply" ? { text } : {}) }), told[name]);
  };
  return { run, all: () => act("opinion:fixall", send({ act: "fixall" }), sent(count())) };
}
