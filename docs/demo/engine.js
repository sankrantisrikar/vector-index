// The bridge to the Rust index. It passes numbers in and reads JSON text out.

export const STRATEGIES = [
  { id: 2, name: "Walk through all" },
  { id: 1, name: "Filter afterwards" },
  { id: 3, name: "Walk on matches" },
  { id: 4, name: "Automatic" },
  { id: 0, name: "Exact scan" },
];

export async function load() {
  const answer = await fetch("index.wasm");
  if (!answer.ok) throw new Error(`index.wasm: ${answer.status}`);
  const { instance } = await WebAssembly.instantiate(await answer.arrayBuffer());
  const rust = instance.exports;
  const read = (address) =>
    JSON.parse(new TextDecoder().decode(new Uint8Array(rust.memory.buffer, address, rust.reply_length())));
  return {
    setup: (shape) => rust.setup(shape),
    grow: (count) => rust.grow(count),
    map: () => read(rust.map_json()),
    search: (at, ef, percent, strategy) => read(rust.search_json(at[0], at[1], ef, percent, strategy)),
    quality: (ef, percent, strategy) => read(rust.quality_json(ef, percent, strategy)),
    /** Microseconds per query. Repeats until the clock of the browser is precise enough. */
    time(ef, percent, strategy) {
      const start = performance.now();
      let rounds = 0;
      while (rounds < 2 || performance.now() - start < 60) {
        rust.run_all(ef, percent, strategy);
        rounds++;
      }
      return ((performance.now() - start) * 1000) / (rounds * 100);
    },
    fingerprint: () => rust.fingerprint() >>> 0,
  };
}
