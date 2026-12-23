export const DRIVER = `(() => {
  const all = () => document.getAnimations();
  const tell = (said) => parent.postMessage(said, "*");
  const kebab = (name) => (name === "cssOffset" ? "offset" : name.replace(/[A-Z]/g, (each) => "-" + each.toLowerCase()));
  const apart = new Set(["offset", "computedOffset", "easing", "composite"]);
  let film = null;
  const seek = (at) => all().forEach((each) => { each.pause(); each.currentTime = at; });
  const play = (at) => all().forEach((each) => { each.currentTime = at; each.play(); });
  function filmed() {
    const root = document.querySelector("svg");
    const copy = root.cloneNode(true);
    const own = [root, ...root.querySelectorAll("*")];
    const twins = [copy, ...copy.querySelectorAll("*")];
    const moved = new Map();
    for (const each of all()) {
      const at = own.indexOf(each.effect && each.effect.target);
      if (at < 0) continue;
      const names = each.effect.getKeyframes().flatMap((frame) => Object.keys(frame)).filter((name) => !apart.has(name));
      moved.set(at, new Set([...(moved.get(at) || []), ...names.map(kebab)]));
    }
    for (const at of moved.keys()) twins[at].style.setProperty("animation", "none", "important");
    return { copy, moved: [...moved].map(([at, names]) => [getComputedStyle(own[at]), twins[at].style, [...names]]) };
  }
  function frame(at, width, height) {
    film ||= filmed();
    seek(at);
    for (const [from, to, names] of film.moved) for (const name of names) to.setProperty(name, from.getPropertyValue(name), "important");
    film.copy.setAttribute("width", width);
    film.copy.setAttribute("height", height);
    return new XMLSerializer().serializeToString(film.copy);
  }
  const count = () => document.body.scrollWidth && tell({ pages: Math.max(1, Math.round((document.body.scrollWidth + 128) / 794)) });
  addEventListener("message", (event) => {
    if (event.source !== parent) return;
    const { act, at, width, height } = event.data;
    if (act === "seek") seek(at);
    if (act === "play") play(at);
    if (act === "page") document.documentElement.style.setProperty("--page", at);
    if (act === "print") print();
    if (act === "frame") tell({ frame: at, svg: frame(at, width, height) });
    if (act === "pages") document.fonts.ready.then(() => new ResizeObserver(count).observe(document.body));
  });
  addEventListener("load", () => tell({ ready: true }));
})()`;

export const DRIVEN = "sha256-iHy2MHQ+uPuJ6Db0VEwixNQDVlrnuM2cWIqrBfniAhU=";
