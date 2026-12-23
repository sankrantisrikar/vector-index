// Line charts of the recorded results, as SVG.

const NS = "http://www.w3.org/2000/svg";
const STYLES = [
  { stroke: "var(--accent)", mark: "circle" },
  { stroke: "var(--wait)", mark: "square" },
  { stroke: "var(--yes)", mark: "diamond" },
  { stroke: "var(--no)", mark: "cross" },
];
const MARKS = {
  circle: "M-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0",
  square: "M-3.6 -3.6h7.2v7.2h-7.2z",
  diamond: "M0 -5l5 5l-5 5l-5 -5z",
  cross: "M-4 -4L4 4M4 -4L-4 4",
};

function add(parent, tag, attributes, text) {
  const element = document.createElementNS(NS, tag);
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, value);
  if (text !== undefined) element.textContent = text;
  parent.append(element);
  return element;
}

const scale = ({ from, to, log }, low, high) => {
  const f = log ? Math.log : (x) => x;
  return (value) => low + ((f(value) - f(from)) / (f(to) - f(from))) * (high - low);
};

/** series: [{ name, points: [{ x, y, note }] }], axis: { title, from, to, log, ticks, text } */
export function chart(title, note, x, y, series) {
  const box = document.createElement("div");
  const heading = document.createElement("h3");
  heading.textContent = title;
  const under = document.createElement("p");
  under.className = "note";
  under.textContent = note;
  const width = 480, height = 300, left = 52, right = 14, top = 26, bottom = 42;
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
  svg.setAttribute("class", "chart");
  svg.setAttribute("role", "img");
  svg.setAttribute("aria-label", `${title}. ${note}`);
  const px = scale(x, left, width - right), py = scale(y, height - bottom, top);
  for (const tick of y.ticks) {
    add(svg, "line", { class: "grid", x1: left, x2: width - right, y1: py(tick), y2: py(tick) });
    add(svg, "text", { x: left - 6, y: py(tick) + 4, "text-anchor": "end" }, y.text(tick));
  }
  for (const tick of x.ticks) add(svg, "text", { x: px(tick), y: height - bottom + 18, "text-anchor": "middle" }, x.text(tick));
  add(svg, "text", { x: left, y: 12 }, y.title);
  add(svg, "text", { x: width - right, y: height - 6, "text-anchor": "end" }, x.title);
  const legend = document.createElement("ul");
  legend.className = "legend";
  series.forEach(({ name, points }, i) => {
    const style = STYLES[i];
    const mark = { d: MARKS[style.mark], stroke: style.stroke, "stroke-width": 2, fill: style.mark === "cross" ? "none" : style.stroke };
    const shown = points.filter((p) => p.x >= x.from && p.x <= x.to && p.y >= y.from && p.y <= y.to);
    add(svg, "polyline", { points: shown.map((p) => `${px(p.x)},${py(p.y)}`).join(" "), fill: "none", stroke: style.stroke, "stroke-width": 2 });
    for (const p of shown) {
      const point = add(svg, "path", { ...mark, transform: `translate(${px(p.x)} ${py(p.y)})` });
      add(point, "title", {}, `${name}: ${p.note}`);
    }
    const item = document.createElement("li");
    const icon = document.createElementNS(NS, "svg");
    icon.setAttribute("viewBox", "-8 -8 16 16");
    add(icon, "path", mark);
    item.append(icon, name);
    legend.append(item);
  });
  box.append(heading, under, svg, legend);
  return box;
}
