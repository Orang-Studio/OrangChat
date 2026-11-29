export function initViewport() {
  const vv = window.visualViewport;
  if (!vv) return;

  const apply = () => {
    document.documentElement.style.setProperty("--oc-vvh", `${vv.height}px`);
  };

  apply();
  vv.addEventListener("resize", apply);
  vv.addEventListener("scroll", apply);
}