{
  const dark = window.matchMedia("(prefers-color-scheme: dark)");
  const look = () => {
    const kept = localStorage.getItem("board.theme") || "dark";
    document.documentElement.dataset.theme = kept === "system" ? (dark.matches ? "dark" : "light") : kept;
  };
  const width = Number(localStorage.getItem("board.size.side-w"));
  if (localStorage.getItem("board.wide") === "1" && window.innerWidth > 700) document.documentElement.style.setProperty("--rail-first", `${width || 232}px`);
  look();
  dark.addEventListener("change", look);
  window.addEventListener("board-theme", look);
}
