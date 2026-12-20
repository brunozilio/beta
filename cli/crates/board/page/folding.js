export function tallyOf(items, index) {
  const before = items[index - 1];
  return items[index]?.kind === "result" && before?.kind === "console" && / · /.test(before.text) ? before.text.trim() : "";
}

export function repeated(items, index) {
  const next = items.slice(index + 1).find((each) => each.kind !== "console");
  return next?.kind === "result" && next.text.trim() === items[index].text.trim();
}
