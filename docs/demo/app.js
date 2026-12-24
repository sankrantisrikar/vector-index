import { STRATEGIES, load } from "./engine.js";
import { draw } from "./draw.js";
import { showBenchmarks } from "./benchmarks.js";

const $ = (id) => document.getElementById(id);
const INDEX = 2, EXACT = 0;
const still = matchMedia("(prefers-reduced-motion: reduce)");

let engine, map, board, frame = 0, step = 0, visit = 0;
const view = { query: [0.55, 0.6], ef: 20, percent: 100, strategy: INDEX, time: 0, result: null };

// ---------------------------------------------------------------- one search on the map

function search({ query, ef, percent, strategy }) {
  const result = engine.search(query, ef, percent, strategy);
  if (result.scanned) {
    // A scan has no path. Show its comparisons in memory order.
    result.steps = map.points.flatMap((point, node) => (percent >= 100 || point[3] < percent ? [[1, 0, node]] : []));
  }
  const answer = new Set(result.answer);
  result.found = result.right.filter((node) => answer.has(node)).length;
  return result;
}

function show(change, { until, play = true } = {}) {
  Object.assign(view, change);
  if (view.percent >= 100 && view.strategy !== EXACT) view.strategy = INDEX;
  view.result = search(view);
  $("ef").value = view.ef;
  $("ef-value").value = view.ef;
  $("percent").value = view.percent;
  $("percent-value").value = view.percent >= 100 ? "all, no filter" : `${view.percent}%`;
  $("time").max = view.result.steps.length;
  $("legend-filter").hidden = view.percent >= 100;
  compareStrategies();
  const end = until ? until(view.result.steps) : view.result.steps.length;
  if (play) animate(end);
  else setTime(end);
}

function setTime(time) {
  view.time = time;
  $("time").value = time;
  board = draw($("map"), map, view);
  const { result } = view;
  const compared = result.steps.slice(0, time).filter(([kind]) => kind !== 2);
  const done = time >= result.steps.length;
  $("compared").innerHTML = `${done ? result.distances : new Set(compared.map(String)).size} <small>of ${map.points.length}</small>`;
  $("found").innerHTML = done
    ? `<span class="${result.found < result.right.length ? "missed" : "complete"}">${result.found}</span> <small>of ${result.right.length}</small>`
    : "<small>searching</small>";
}

function animate(end) {
  stop();
  if (still.matches) return setTime(end);
  const begin = performance.now(), length = 3200 * Math.max(0.3, end / view.result.steps.length);
  $("play").textContent = "Pause";
  const tick = (now) => {
    const share = Math.min(1, Math.max(0, now - begin) / length);
    setTime(Math.round(share * end));
    if (share < 1) frame = requestAnimationFrame(tick);
    else stop();
  };
  frame = requestAnimationFrame(tick);
}

function stop() {
  cancelAnimationFrame(frame);
  frame = 0;
  $("play").textContent = "Play";
}

function compareStrategies() {
  const filtered = view.percent < 100;
  const shown = STRATEGIES.filter(({ id }) => filtered || id === INDEX || id === EXACT);
  const label = ({ id, name }) => (!filtered && id === INDEX ? "Index" : name);
  $("strategies").replaceChildren(...shown.map((strategy) => {
    const result = search({ ...view, strategy: strategy.id });
    const row = document.createElement("tr");
    row.className = strategy.id === view.strategy ? "current" : "";
    row.innerHTML = `<th scope="row">${label(strategy)}</th><td>${result.distances}</td><td>${result.found} of ${result.right.length}</td>`;
    return row;
  }));
  $("strategy").replaceChildren(...shown.map((strategy) => new Option(label(strategy), strategy.id, false, strategy.id === view.strategy)));
}

// ---------------------------------------------------------------- the large set

let built = null;
const pause = () => new Promise((resolve) => setTimeout(resolve));

async function build(shape) {
  built = null;
  $("measured").hidden = true;
  $("progress").hidden = false;
  engine.setup(shape);
  const begin = performance.now();
  let count = 0;
  while (count < 20000) {
    count = engine.grow(250);
    $("progress").value = count;
    $("measure-status").textContent = `Building: ${count.toLocaleString("en")} of 20,000 vectors.`;
    await pause();
  }
  built = { shape, seconds: (performance.now() - begin) / 1000 };
  $("progress").hidden = true;
}

function measure() {
  const ef = +$("large-ef").value, percent = +$("large-percent").value;
  $("large-ef-value").value = ef;
  $("large-percent-value").value = percent >= 100 ? "all, no filter" : `${percent}%`;
  if (!built) return null;
  const strategy = percent >= 100 ? INDEX : 4;
  const quality = engine.quality(ef, percent, strategy);
  const recall = quality.found / quality.wanted;
  $("m-recall").innerHTML = `${(100 * recall).toFixed(1)}% <small>${quality.found} of ${quality.wanted}</small>`;
  $("m-time").textContent = `${engine.time(ef, percent, strategy).toFixed(0)} µs`;
  $("m-exact").textContent = `${engine.time(ef, percent, EXACT).toFixed(0)} µs`;
  $("m-distances").innerHTML = `${quality.distances.toLocaleString("en")} <small>of 20,000</small>`;
  $("measure-status").textContent = `Built in ${built.seconds.toFixed(1)} s, in this browser.`;
  $("measured").hidden = false;
  return recall;
}

async function buildAndMeasure(shape) {
  setBusy(true);
  $("shape").value = shape;
  try {
    await build(shape);
    return measure();
  } finally {
    setBusy(false);
  }
}

// ---------------------------------------------------------------- the guided steps

const toGround = (steps) => steps.findIndex(([kind, layer]) => kind === 0 && layer === 0) + 1;
const percentText = (share) => `${(100 * share).toFixed(0)}%`;
const EASY = [0.55, 0.6], HARD = [0.45, 0.45];

const STEPS = [
  {
    title: "The slow way compares everything",
    text: (r) => `Find the 10 points closest to the cross. An exact scan compares all ${r.distances} points. That is always right, but the work grows with the data.`,
    run: () => show({ query: EASY, ef: 20, percent: 100, strategy: EXACT }),
  },
  {
    title: "The index starts at the top",
    text: () => "The top layer has few points and long links. The search follows the link that gets closest to the query, until no link gets closer. Then it goes down one layer.",
    run: () => show({ query: EASY, ef: 20, percent: 100, strategy: INDEX }, { until: toGround }),
  },
  {
    title: "On the ground it follows the closest points",
    text: (r) => `It keeps the 20 best points so far and stops when nothing closer is waiting. It found ${r.found} of the 10 right answers with ${r.distances} comparisons instead of 500.`,
    run: () => show({ query: EASY, ef: 20, percent: 100, strategy: INDEX }),
  },
  {
    title: "It can miss",
    text: (r) => `This query is between two groups. With an effort of 10, the search goes to the wrong one and stops. It misses ${10 - r.found} of the 10 right answers and does not know it.`,
    run: () => show({ query: HARD, ef: 10, percent: 100, strategy: INDEX }),
  },
  {
    title: "More effort finds them",
    text: (r) => `With an effort of 40 the search looks around for longer: ${r.distances} comparisons and ${r.found} of 10 right. This one number trades speed for recall.`,
    run: () => show({ query: HARD, ef: 40, percent: 100, strategy: INDEX }),
  },
  {
    title: "A filter changes the problem",
    text: () => "Now only 10% of the points are allowed. The table shows five ways to do it. Walking only on matching points gets stuck here. With so few matches a scan of just those is cheap, so the automatic choice does that.",
    run: () => show({ query: EASY, ef: 20, percent: 10, strategy: 2 }),
  },
  {
    title: "Noise in many dimensions defeats it",
    focus: "measure",
    text: () => "Your browser now builds two indexes with 20,000 vectors each: first clustered data, then uniform noise.",
    async run(current) {
      $("large-ef").value = 30;
      $("large-percent").value = 100;
      const clustered = await buildAndMeasure(0);
      if (current !== visit) return;
      const uniform = await buildAndMeasure(1);
      if (current !== visit) return;
      $("step-text").textContent = `With the same settings the index finds ${percentText(clustered)} of the right answers in clustered data and ${percentText(uniform)} in uniform noise. In noise all points are about equally far away, so no link leads clearly closer.`;
    },
  },
  {
    title: "Measured against hnswlib and FAISS",
    focus: "bench",
    text: () => "These results are recorded, on 60,000 to 100,000 vectors. At equal settings, recall is about the same as with both libraries. Select a data set to compare the speed.",
    run: () => {},
  },
];

async function go(to) {
  step = to;
  visit++;
  stop();
  const { title, text, run, focus = "map" } = STEPS[step];
  document.body.dataset.focus = focus;
  $("step-count").textContent = `Step ${step + 1} of ${STEPS.length}`;
  $("step-title").textContent = title;
  $("next").textContent = step === STEPS.length - 1 ? "Start again" : "Next";
  $("back").disabled = step === 0;
  const running = run(visit);
  $("step-text").textContent = text(view.result);
  await running;
}

function setBusy(busy) {
  document.body.dataset.state = busy ? "busy" : "ready";
  for (const control of document.querySelectorAll("button, input, select")) control.disabled = busy;
  if (!busy) $("back").disabled = step === 0;
}

function fail(error) {
  document.body.dataset.state = "error";
  $("error").hidden = false;
  $("error").textContent = `The index could not start (${error.message}). Reload the page, or use a current browser with WebAssembly.`;
  $("step-count").textContent = "Not available";
  $("step-title").textContent = "The index did not load";
}

// ---------------------------------------------------------------- controls

function connect() {
  $("next").onclick = () => go((step + 1) % STEPS.length);
  $("back").onclick = () => go(step - 1);
  $("play").onclick = () => {
    if (frame) stop();
    else animate(view.result.steps.length);
  };
  $("time").oninput = (event) => { stop(); setTime(+event.target.value); };
  $("ef").oninput = (event) => { stop(); show({ ef: +event.target.value }, { play: false }); };
  $("percent").oninput = (event) => { stop(); show({ percent: +event.target.value }, { play: false }); };
  $("strategy").onchange = (event) => show({ strategy: +event.target.value });
  $("random").onclick = () => show({ query: [Math.random(), Math.random()] });
  $("map").onclick = (event) => {
    const query = board.pick(event.offsetX, event.offsetY);
    if (query) show({ query });
  };
  $("build").onclick = () => { visit++; buildAndMeasure(+$("shape").value).catch(fail); };
  $("shape").onchange = () => { visit++; buildAndMeasure(+$("shape").value).catch(fail); };
  $("large-ef").oninput = measure;
  $("large-percent").oninput = measure;
  new ResizeObserver(() => { board = draw($("map"), map, view); }).observe($("map"));
  matchMedia("(prefers-color-scheme: dark)").onchange = () => draw($("map"), map, view);
}

try {
  engine = await load();
  engine.setup(0);
  map = engine.map();
  measure();
  await go(0);
  connect();
  setBusy(false);
  window.engine = engine; // For the browser tests, and for curious visitors.
} catch (error) {
  fail(error);
}
showBenchmarks();
