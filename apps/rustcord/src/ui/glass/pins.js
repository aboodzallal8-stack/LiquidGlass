// A button on the picture under the pointer that hands it to RustCord. Runs in
// Pinterest's page, reads nothing but that picture's address, and only on a click.
(() => {
  if (window.top !== window) return;
  const post = window.ipc && window.ipc.postMessage.bind(window.ipc);
  if (!post) return;
  let button, picture;
  const best = (img) => {
    const set = (img.srcset || "").split(",").map((s) => s.trim().split(/\s+/)[0]).filter(Boolean);
    return set[set.length - 1] || img.currentSrc || img.src;
  };
  const make = () => {
    button = document.createElement("button");
    button.type = "button";
    button.textContent = "＋ __LABEL__";
    button.style.cssText = "position:fixed;z-index:2147483647;display:none;padding:9px 14px;border:0;border-radius:18px;font:600 14px sans-serif;color:#fff;background:linear-gradient(135deg,#7c5cff,#ff4fa3);box-shadow:0 4px 18px rgba(0,0,0,.45);cursor:pointer";
    button.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopImmediatePropagation();
      if (e.isTrusted && picture) post("__SECRET__" + best(picture));
    }, true);
    document.documentElement.appendChild(button);
  };
  document.addEventListener("pointermove", (e) => {
    if (button && button.contains(e.target)) return;
    // (Links and shades lie over the pictures.)
    const img = document.elementsFromPoint(e.clientX, e.clientY).find((n) => n.tagName === "IMG");
    const box = img && img.getBoundingClientRect();
    if (!box || box.width < 110 || box.height < 110) {
      if (button) button.style.display = "none";
      return;
    }
    if (!button || !button.isConnected) make();
    picture = img;
    button.style.left = Math.max(box.left, 0) + 10 + "px";
    button.style.top = Math.max(box.top, 0) + 10 + "px";
    button.style.display = "block";
  }, { capture: true, passive: true });
  document.addEventListener("scroll", () => { if (button) button.style.display = "none"; }, { capture: true, passive: true });
})();
