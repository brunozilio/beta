export function crumbs(path) {
  const names = path.split("/").filter(Boolean);
  return [{ name: "/", path: "/" }, ...names.map((name, index) => ({ name, path: `/${names.slice(0, index + 1).join("/")}` }))];
}

export function toggled(held, path) {
  if (held.includes(path)) return held.filter((each) => each !== path);
  return [...held.filter((each) => !each.startsWith(`${path}/`)), path];
}
