import { PLANT_STRIDE, SOIL_STRIDE, SHRUB_STRIDE, SUMMARY_SIZE } from './model-layout.js?v=18';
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

function clearJob() {
  job?.channel.port1.close();
  job?.channel.port2.close();
  job = null;
}

function jump() {
  if (!job) return;
  const start = performance.now();
  // Yield to Stop and condition changes between batches. Posting to a port
  // avoids the cumulative delay from a long chain of nested browser timers.
  const step = job.batch;
  const from = job.done;
  do {
    const batch = Math.min(job.target - job.done, step);
    sim.advance(batch);
    job.done += batch;
  } while (job.done < job.target && performance.now() - start < 25);
  if (job.done === job.target) {
    const { done } = job;
    clearJob();
    snapshot(true);
    postMessage({ type: 'jump-done', days: done, stopped: false });
  } else {
    if (performance.now() - job.reported > 100) {
      postMessage({ type: 'progress', days: job.done, target: job.target });
      job.reported = performance.now();
    }
    const ms = Math.max(1, performance.now() - start);
    job.batch = Math.max(1, Math.min(128, Math.round((job.done - from) * 26 / ms)));
    job.channel.port2.postMessage(null);
  }
}

async function load() {
  try {
    const response = await fetch('./meadow.wasm?v=18');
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
        clearJob();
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
        job = { done: 0, target: data.days, reported: 0, channel: new MessageChannel(),
          batch: sim.grid_width() > 100 ? 1 : 8 };
        job.channel.port1.onmessage = jump;
        jump();
        break;
      case 'stop':
        if (job) {
          const { done } = job;
          clearJob();
          snapshot(true);
          postMessage({ type: 'jump-done', days: done, stopped: true });
        }
        break;
      default:
        break;
    }
  } catch (error) {
    clearJob();
    postMessage({ type: 'error', detail: error.message });
  }
};

load();
