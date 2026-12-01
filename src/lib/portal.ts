// Moves an element to the end of <body>. Needed for anything positioned
// against the window (tooltips) that sits inside a transformed box: a
// transform makes the box, not the window, the reference for `position: fixed`.
export function portal(node: HTMLElement) {
  document.body.appendChild(node);
  return {
    destroy() {
      node.remove();
    },
  };
}
