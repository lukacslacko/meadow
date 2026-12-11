import { PLANT_STRIDE, SOIL_STRIDE, SHRUB_STRIDE, SUMMARY_SIZE } from './model-layout.js?v=17';
const INITIAL_SEED = 87236419;

let sim;
let job = null;

function snapshot(ticked = false) {
  const length = sim.snapshot();
  const grid = sim.grid_width();
  const memory = sim.memory.buffer;
  const plants = new Float32Array(memory, sim.plant_ptr(), length * PLANT_STRIDE).slice();
  const soil = new Float32Array(memory, sim.soil_ptr(), grid * grid * SOIL_STRIDE).slice();
  const shrubs = new Float32Array(memory, sim.shrub_ptr(), sim.shrub_count() * SHRUB_STRIDE).slice();
  const summary = new Float32Array(memory, sim.summary_ptr(), SUMMARY_SIZE).slice();
  postMessage({ type: 'snapshot', grid, plants, soil, shrubs, summary, ticked }, [plants.buffer, soil.buffer, shrubs.buffer, summary.buffer]);
}

function jump() {
  if (!job) return;
  const start = performance.now();
  const step = sim.grid_width() > 20 ? 12 : 60;
  do {
    const batch = Math.min(job.target - job.done, step);
    sim.advance(batch);
    job.done += batch;
  } while (job.done < job.target && performance.now() - start < 25);
  if (job.done === job.target) {
    const { done } = job;
    job = null;
    snapshot(true);
    postMessage({ type: 'jump-done', days: done, stopped: false });
  } else {
    if (performance.now() - job.reported > 100) {
      postMessage({ type: 'progress', days: job.done, target: job.target });
      job.reported = performance.now();
    }
    setTimeout(jump, 0);
  }
}

async function load() {
  try {
    const response = await fetch('./meadow.wasm?v=17');
    if (!response.ok) throw new Error(`WebAssembly HTTP ${response.status}`);
    const module = await WebAssembly.instantiate(await response.arrayBuffer());
    sim = module.instance.exports;
    sim.reset(INITIAL_SEED, 100, 0);
    postMessage({ type: 'ready' });
    snapshot();
  } catch (error) {
    postMessage({ type: 'error', detail: error.message });
  }
}

onmessage = ({ data }) => {
  if (!sim) return;
  try {
    switch (data.type) {
      case 'advance':
        if (!job) {
          sim.advance(data.days);
          snapshot(true);
        }
        break;
      case 'conditions':
        sim.set_conditions(...data.values);
        break;
      case 'view':
        if (!job) {
          sim.set_view(data.x ?? NaN, data.z ?? NaN, data.selected);
          snapshot();
        }
        break;
      case 'reset':
        job = null;
        sim.set_conditions(...data.values);
        sim.reset(INITIAL_SEED, data.grid, Number(data.empty));
        snapshot();
        break;
      case 'sow': {
        if (job) break;
        const { species, x, z, count, genes } = data;
        const placed = sim.sow(species, x ?? NaN, z ?? NaN, count, ...genes);
        snapshot();
        postMessage({ type: 'sown', count: placed });
        break;
      }
      case 'jump':
        if (job) break;
        job = { done: 0, target: data.days, reported: 0 };
        jump();
        break;
      case 'stop':
        if (job) {
          const { done } = job;
          job = null;
          snapshot(true);
          postMessage({ type: 'jump-done', days: done, stopped: true });
        }
        break;
      default:
        break;
    }
  } catch (error) {
    job = null;
    postMessage({ type: 'error', detail: error.message });
  }
};

load();
