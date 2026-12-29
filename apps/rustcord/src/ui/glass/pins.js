// A press on a picture hands it to RustCord instead of opening its page, and a
// label on the one under the pointer says so. Runs in Pinterest's page, reads
// nothing but that picture's address, and only on a click.
(() => {
  if (window.top !== window) return;
  const post = window.ipc && window.ipc.postMessage.bind(window.ipc);
  if (!post) return;
  let label;
  const best = (img) => {
    const set = (img.srcset || "").split(",").map((s) => s.trim().split(/\s+/)[0]).filter(Boolean);
    return set[set.length - 1] || img.currentSrc || img.src;
  };
  const area = (b) => b.width * b.height;
  // The picture that a click here is for, if it is for one: not for a button on
  // it (Save), nor for the sign-in that lies over all of them.
  const under = (e) => {
    if (!(e.target instanceof Element) || e.target.closest("form,input,textarea,dialog,[role=dialog],[role=menu],[aria-modal=true]")) return;
    const img = document.elementsFromPoint(e.clientX, e.clientY).find((n) => n.tagName === "IMG");
    const box = img && img.getBoundingClientRect();
    if (!box || box.width < 110 || box.height < 80 || !best(img).startsWith("https://i.pinimg.com/")) return;
    const control = e.target.closest("button,[role=button],a");
    if (control && !control.contains(img) && area(control.getBoundingClientRect()) < area(box) / 2) return;
    return { img, box };
  };
  const hide = () => { if (label) label.style.display = "none"; };
  document.addEventListener("click", (e) => {
    const on = e.isTrusted && !e.ctrlKey && !e.metaKey && !e.shiftKey && under(e);
    if (!on) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    post("__SECRET__" + best(on.img));
  }, true);
  document.addEventListener("pointermove", (e) => {
    const on = under(e);
    if (!on) return hide();
    if (!label || !label.isConnected) {
      label = document.createElement("div");
      label.textContent = "＋ __LABEL__";
      label.style.cssText = "position:fixed;z-index:2147483647;pointer-events:none;padding:9px 14px;border-radius:18px;font:600 14px sans-serif;color:#fff;background:linear-gradient(135deg,#7c5cff,#ff4fa3);box-shadow:0 4px 18px rgba(0,0,0,.45)";
      document.documentElement.appendChild(label);
    }
    label.style.left = Math.max(on.box.left, 0) + 10 + "px";
    label.style.top = Math.max(on.box.top, 0) + 10 + "px";
    label.style.display = "block";
  }, { capture: true, passive: true });
  document.addEventListener("scroll", hide, { capture: true, passive: true });
})();
