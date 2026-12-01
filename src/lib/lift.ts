// Hover growth for boxes of any size. A plain percentage makes a wide box
// swell into its neighbours while a small one barely moves, so the scale is
// worked out from the box: `grow` pixels per side along its longer edge.
export function lift(node: HTMLElement, grow = 3) {
  const measure = () => {
    const size = Math.max(node.offsetWidth, node.offsetHeight);
    if (size > 0) node.style.setProperty("--lift", String(1 + (2 * grow) / size));
  };
  node.addEventListener("pointerenter", measure);
  return {
    destroy() {
      node.removeEventListener("pointerenter", measure);
    },
  };
}
