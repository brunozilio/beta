{
  const dark = window.matchMedia("(prefers-color-scheme: dark)");
  const look = () => {
    const kept = localStorage.getItem("board.theme") || "dark";
    document.documentElement.dataset.theme = kept === "system" ? (dark.matches ? "dark" : "light") : kept === "light" ? "light" : "dark";
  };
  look();
  dark.addEventListener("change", look);
  window.addEventListener("storage", (event) => event.key === "board.theme" && look());
}
