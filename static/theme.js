(function () {
  var meta = document.querySelector('meta[name="color-scheme"]');
  if (!meta) {
    return;
  }
  var stored = null;
  try {
    stored = localStorage.getItem("rustpress-theme");
  } catch (error) {
    stored = null;
  }
  meta.content = stored === "dark" ? "dark" : "light";
  document.documentElement.classList.toggle("dark", meta.content === "dark");
})();
