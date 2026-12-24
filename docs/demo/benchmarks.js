import { chart } from "./charts.js";

const $ = (id) => document.getElementById(id);
const number = (value) => value.toLocaleString("en");
const share = (value) => `${+(100 * value).toFixed(1)}%`;

async function read(name) {
  const answer = await fetch(`results/${name}.json`);
  if (!answer.ok) throw new Error(`results/${name}.json: ${answer.status}`);
  return answer.json();
}

function speedChart(set, compare) {
  const line = (name, points) => ({
    name,
    points: points.map((p) => ({ x: p.recall, y: p.qps, note: `effort ${p.ef}, recall ${share(p.recall)}, ${number(p.qps)} queries per second` })),
  });
  const libraries = compare.sets.find(({ name }) => name === set.name).libraries;
  const series = [
    line("this index", set.points),
    line("hnswlib", libraries.hnswlib.points),
    line("FAISS", libraries.faiss.points),
    line("exact scan", [{ ...set.exact, ef: "none" }]),
  ];
  const lowest = Math.min(...set.points.map((p) => p.recall));
  const from = Math.floor(lowest * 10) / 10;
  const ticks = [];
  for (let tick = from; tick < 1.001; tick += (1 - from) / 5) ticks.push(tick);
  return chart(
    "Speed against recall",
    `${number(set.vectors)} vectors, ${set.dim} dimensions, one thread. Up and to the right is better.`,
    { title: "recall@10", from, to: 1, ticks, text: share },
    { title: "queries per second (log)", from: 50, to: 200000, log: true, ticks: [100, 1000, 10000, 100000], text: number },
    series,
  );
}

function dimensionChart({ rows, vectors }) {
  const of = (shape) => rows.filter((row) => row.shape === shape)
    .map((row) => ({ x: row.dim, y: row.recall, note: `${row.dim} dimensions, recall ${share(row.recall)}` }));
  return chart(
    "Recall falls with the dimensions of noise",
    `${number(vectors)} vectors, effort 32. Clustered data stays easy.`,
    { title: "dimensions (log)", from: 1.8, to: 280, log: true, ticks: [2, 4, 8, 16, 32, 64, 128, 256], text: String },
    { title: "recall@10", from: 0, to: 1.02, ticks: [0, 0.25, 0.5, 0.75, 1], text: share },
    [{ name: "uniform noise", points: of("uniform") }, { name: "clustered", points: of("clustered") }],
  );
}

export async function showBenchmarks() {
  try {
    const [recall, compare, dimensions] = await Promise.all(["recall", "compare", "dimensions"].map(read));
    const { cpu, date, commit } = recall.environment;
    $("bench-source").textContent = `Recorded on ${date.slice(0, 10)}, ${cpu}, commit ${commit}. Other programs were running. Details are in docs/benchmarks.md.`;
    const buttons = recall.sets.map((set) => {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = set.name;
      button.onclick = () => {
        buttons.forEach((other) => other.setAttribute("aria-pressed", other === button));
        $("charts").replaceChildren(speedChart(set, compare), dimensionChart(dimensions));
      };
      return button;
    });
    $("sets").replaceChildren(...buttons);
    // Noise first: its curve shows the whole trade between speed and recall.
    buttons[recall.sets.findIndex(({ name }) => name === "uniform")].click();
  } catch (error) {
    $("bench-source").textContent = `The recorded results could not be loaded (${error.message}). The search above still works.`;
  }
}
