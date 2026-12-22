{
  const standIn = () => {
    const kept = new Map();
    return { getItem: (key) => kept.get(key) ?? null, setItem: (key, text) => void kept.set(key, String(text)), removeItem: (key) => void kept.delete(key) };
  };
  for (const name of ["localStorage", "sessionStorage"]) {
    try {
      window[name].setItem("probe", "1");
      window[name].removeItem("probe");
    } catch {
      Object.defineProperty(window, name, { configurable: true, value: standIn() });
    }
  }
}
