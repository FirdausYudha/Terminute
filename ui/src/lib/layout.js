// Pure split-tree helpers shared by the workspace stores (state.js) and the
// Panes view. A workspace's layout is one of:
//   { t: "leaf",  s: sessionId }
//   { t: "split", id, dir: "row"|"col", a: node, b: node, r: 0..1 }
export const leaf = (s) => ({ t: "leaf", s });

export function sessionsIn(node, out = []) {
  if (!node) return out;
  if (node.t === "leaf") out.push(node.s);
  else {
    sessionsIn(node.a, out);
    sessionsIn(node.b, out);
  }
  return out;
}

// Replace the leaf showing `sid` with fn(leaf); other nodes untouched.
export function mapLeaf(node, sid, fn) {
  if (node.t === "leaf") return node.s === sid ? fn(node) : node;
  return { ...node, a: mapLeaf(node.a, sid, fn), b: mapLeaf(node.b, sid, fn) };
}

// Remove the leaf for `sid`, collapsing its split. Returns null if the whole
// tree is gone.
export function prune(node, sid) {
  if (!node) return null;
  if (node.t === "leaf") return node.s === sid ? null : node;
  const a = prune(node.a, sid);
  const b = prune(node.b, sid);
  if (!a) return b;
  if (!b) return a;
  return { ...node, a, b };
}

// Insert `node` beside the leaf showing `targetSid`, splitting it in the
// direction implied by `side` (left/right -> row, top/bottom -> col). `node`
// takes the left/top slot for "left"/"top", else the right/bottom slot.
export function insertBeside(tree, targetSid, node, side, id) {
  const dir = side === "left" || side === "right" ? "row" : "col";
  const first = side === "left" || side === "top";
  return mapLeaf(tree, targetSid, (lf) => ({
    t: "split",
    id,
    dir,
    a: first ? node : lf,
    b: first ? lf : node,
    r: 0.5,
  }));
}

export function setR(node, id, r) {
  if (!node || node.t === "leaf") return node;
  if (node.id === id) return { ...node, r };
  return { ...node, a: setR(node.a, id, r), b: setR(node.b, id, r) };
}

// Map every leaf to a {x,y,w,h} box in percent, and list each split's divider
// with the box it divides (so a drag can convert pixels to a ratio).
export function computeRects(root) {
  const rects = {};
  const dividers = [];
  walk(root, { x: 0, y: 0, w: 100, h: 100 });
  return { rects, dividers };

  function walk(node, box) {
    if (!node) return;
    if (node.t === "leaf") {
      rects[node.s] = box;
      return;
    }
    if (node.dir === "row") {
      const w1 = box.w * node.r;
      dividers.push({ id: node.id, dir: "row", box, r: node.r });
      walk(node.a, { ...box, w: w1 });
      walk(node.b, { x: box.x + w1, y: box.y, w: box.w - w1, h: box.h });
    } else {
      const h1 = box.h * node.r;
      dividers.push({ id: node.id, dir: "col", box, r: node.r });
      walk(node.a, { ...box, h: h1 });
      walk(node.b, { x: box.x, y: box.y + h1, w: box.w, h: box.h - h1 });
    }
  }
}
