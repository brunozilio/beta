const DRAWINGS = {
  passkey: '<circle cx="10" cy="7.5" r="4" fill="currentColor"/><path d="M2.5 20c0-4 3.2-6.5 7.5-6.5 1.2 0 2.3.2 3.3.6a5 5 0 0 0 1.2 4.6V20Z" fill="currentColor"/><circle cx="18" cy="14" r="2.6"/><path d="M18 16.6V22m0-2.4h2"/>',
  company: '<path d="M4 20.5v-16h9v16M13 9.500h7v11M2.500 20.500h19M7 8h.01M10 8h.01M7 12h.01M10 12h.01M7 16h.01M10 16h.01M16.500 13h.01M16.500 16.500h.01"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c5 5 5 13 0 18M12 3c-5 5-5 13 0 18"/>',
  down: '<path d="m7 10 5 5 5-5"/>',
};

export function el(tag, given = {}, ...children) {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(given)) {
    if (value === undefined || value === null || value === false) continue;
    if (name.startsWith("on")) node.addEventListener(name.slice(2), value);
    else node.setAttribute(name, value === true ? "" : String(value));
  }
  node.append(...children.flat(2).filter((each) => each !== null && each !== undefined));
  return node;
}

export function drawing(name) {
  const held = document.createElement("template");
  held.innerHTML = `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${DRAWINGS[name]}</svg>`;
  return held.content.firstChild;
}

export function mark(brand) {
  const letter = brand.charAt(0);
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'><rect width='32' height='32' rx='8' fill='#141414'/><text x='16' y='23' font-family='Georgia, serif' font-size='22' text-anchor='middle' fill='#d97757'>${letter}</text></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}
