// Draws the layers on a canvas. Layer 0 is the ground and gets most of the height.

const SKEW = 0.1;
const START = 0, COMPARE = 1, EXPAND = 2;

const colour = (name) => getComputedStyle(document.body).getPropertyValue(name).trim();

function layout(canvas, layers) {
  const width = canvas.clientWidth, height = canvas.clientHeight;
  const gap = 26, label = 18;
  const upper = Math.round(height * 0.17);
  const planes = [];
  let top = label;
  for (let layer = layers - 1; layer >= 0; layer--) {
    const tall = layer ? upper : height - top - 6;
    planes[layer] = { top, height: tall };
    top += tall + gap;
  }
  const margin = 8, span = (width - 2 * margin) * (1 - SKEW), shift = (width - 2 * margin) * SKEW;
  return {
    width, height, planes,
    place: ([x, y], layer) => [
      margin + x * span + (1 - y) * shift,
      planes[layer].top + y * planes[layer].height,
    ],
    /** The point of the ground layer under the pointer, or null. */
    pick(px, py) {
      const y = (py - planes[0].top) / planes[0].height;
      const x = (px - margin - (1 - y) * shift) / span;
      return x >= 0 && x <= 1 && y >= 0 && y <= 1 ? [x, y] : null;
    },
  };
}

/** What is known after the first `time` steps of the search. */
export function progress(result, time) {
  const compared = new Map(), followed = new Map(), path = [];
  for (const [kind, layer, node] of result.steps.slice(0, time)) {
    const key = `${layer}:${node}`;
    if (kind === START || kind === COMPARE) compared.set(key, [layer, node]);
    if (kind === START) path.push([layer, node]);
    if (kind === EXPAND) {
      followed.set(key, [layer, node]);
      path.push([layer, node]);
    }
  }
  return { compared, followed, path, done: time >= result.steps.length };
}

export function draw(canvas, map, view) {
  const ratio = window.devicePixelRatio || 1;
  const board = layout(canvas, map.links.length);
  canvas.width = board.width * ratio;
  canvas.height = board.height * ratio;
  const pen = canvas.getContext("2d");
  pen.scale(ratio, ratio);
  const c = Object.fromEntries(["ink", "soft", "line", "sunk", "accent", "yes", "no", "wait", "sheet"].map((n) => [n, colour(`--${n}`)]));
  const at = (node, layer) => board.place(map.points[node], layer);
  const { result, percent, query } = view;
  const now = progress(result, view.time);

  const line = (from, to) => { pen.beginPath(); pen.moveTo(...from); pen.lineTo(...to); pen.stroke(); };
  const dot = ([x, y], radius, fill, stroke) => {
    pen.beginPath();
    pen.arc(x, y, radius, 0, 7);
    if (fill) { pen.fillStyle = fill; pen.fill(); }
    if (stroke) { pen.strokeStyle = stroke; pen.lineWidth = 1.8; pen.stroke(); }
  };

  for (let layer = map.links.length - 1; layer >= 0; layer--) {
    const corners = [[0, 0], [1, 0], [1, 1], [0, 1]].map((corner) => board.place(corner, layer));
    pen.beginPath();
    corners.forEach((corner, i) => (i ? pen.lineTo(...corner) : pen.moveTo(...corner)));
    pen.closePath();
    pen.fillStyle = c.sunk; pen.fill();
    pen.strokeStyle = c.line; pen.lineWidth = 1; pen.stroke();
    const members = map.points.filter((point) => point[2] >= layer).length;
    pen.fillStyle = c.soft;
    pen.font = `13px ${colour("--font")}`;
    pen.fillText(layer ? `Layer ${layer}: ${members} points` : `Ground layer: all ${members} points`, 8, board.planes[layer].top - 5);
    pen.strokeStyle = c.line;
    pen.globalAlpha = layer ? 0.9 : 0.55;
    for (const [from, to] of map.links[layer]) line(at(from, layer), at(to, layer));
    pen.globalAlpha = 1;
    map.points.forEach((point, node) => {
      if (point[2] < layer) return;
      const matches = percent < 100 && point[3] < percent;
      dot(at(node, layer), matches ? 3.2 : 1.9, matches ? c.wait : c.soft);
    });
  }

  pen.strokeStyle = c.accent;
  pen.lineWidth = 2;
  for (let i = 1; i < now.path.length; i++) {
    const [fromLayer, from] = now.path[i - 1], [toLayer, to] = now.path[i];
    // On the ground the search jumps between waiting nodes, so only the way down is one line.
    if (fromLayer || toLayer) {
      pen.setLineDash(fromLayer === toLayer ? [] : [4, 4]);
      line(at(from, fromLayer), at(to, toLayer));
    }
  }
  pen.setLineDash([]);
  for (const [key, [layer, node]] of now.compared) {
    if (now.followed.has(key)) dot(at(node, layer), 4.2, c.accent);
    else dot(at(node, layer), 3.8, c.sheet, c.accent);
  }

  if (now.done) {
    const answer = new Set(result.answer);
    for (const node of result.right) {
      const [x, y] = at(node, 0);
      pen.lineWidth = 3;
      if (answer.has(node)) {
        pen.fillStyle = c.yes; pen.fillRect(x - 5, y - 5, 10, 10);
        pen.strokeStyle = c.sheet; pen.lineWidth = 1; pen.strokeRect(x - 5, y - 5, 10, 10);
      } else {
        pen.strokeStyle = c.no;
        line([x - 5, y - 5], [x + 5, y + 5]);
        line([x + 5, y - 5], [x - 5, y + 5]);
      }
    }
  }
  for (let layer = 0; layer < map.links.length; layer++) {
    const [x, y] = board.place(query, layer), arm = layer ? 5 : 10;
    pen.lineCap = "round";
    for (const [stroke, wide] of [[c.sheet, 6], [c.ink, 2.6]]) {
      pen.strokeStyle = stroke; pen.lineWidth = wide;
      line([x - arm, y], [x + arm, y]);
      line([x, y - arm], [x, y + arm]);
    }
    pen.lineCap = "butt";
  }
  return board;
}
