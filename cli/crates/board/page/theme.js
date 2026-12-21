{
  const dark = window.matchMedia("(prefers-color-scheme: dark)");
  const look = () => {
    const kept = localStorage.getItem("board.theme") || "dark";
    document.documentElement.dataset.theme = kept === "system" ? (dark.matches ? "dark" : "light") : kept;
  };
  look();
  dark.addEventListener("change", look);
  window.addEventListener("board-theme", look);
}
