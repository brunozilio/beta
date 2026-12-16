export const brand = { name: "", title: "", mark: "" };

function icon(mark) {
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'><rect width='32' height='32' rx='8' fill='#141414'/><text x='16' y='23' font-family='Georgia' font-size='22' text-anchor='middle' fill='#d97757'>${mark}</text></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

export function named(name) {
  if (!name || name === brand.name) return;
  brand.name = name;
  brand.title = name.charAt(0).toUpperCase() + name.slice(1);
  brand.mark = brand.title.charAt(0);
  document.title = brand.title;
  const link = document.getElementById("icon");
  if (link) link.href = icon(brand.mark);
}
