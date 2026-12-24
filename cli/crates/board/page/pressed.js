const SOON = 300;
const LATE = 150;
const SPOKEN = "[aria-busy='true'], .send, .sel-row, .set-toggle";
let last = { button: null, at: 0 };

export function watchPresses(root, clock = () => performance.now()) {
  root.addEventListener("click", (event) => (last = { button: event.target.closest?.("button") || null, at: clock() }), true);
}

export function waited(sent, clock = () => performance.now()) {
  const { button, at } = last;
  if (!button || clock() - at > SOON || button.matches(SPOKEN)) return sent;
  const timer = setTimeout(() => button.toggleAttribute("data-wait", true), LATE);
  const over = () => {
    clearTimeout(timer);
    button.toggleAttribute("data-wait", false);
  };
  sent.then(over, over);
  return sent;
}
