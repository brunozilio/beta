const SELDOM = 3600000;
const AGAIN = 60000;
const USES = ["pointerdown", "keydown", "wheel"];

export function createStay({ send, now = Date.now }) {
  let next = 0;
  return async function used() {
    if (now() < next) return;
    next = now() + SELDOM;
    const heard = await send().then(() => true, () => false);
    if (!heard) next = now() + AGAIN;
  };
}

export function watchUse(used, on = window) {
  for (const name of USES) on.addEventListener(name, used, { capture: true, passive: true });
}
