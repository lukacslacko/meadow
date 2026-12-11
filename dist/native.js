import { PLANT_STRIDE, SOIL_STRIDE, SHRUB_STRIDE } from './model-layout.js?v=17';

export class NativeSimulation {
  constructor(bridge) {
    this.bridge = bridge;
    this.queue = Promise.resolve();
    this.job = null;
    this.view = {};
    this.postMessage({ type: 'initialize' });
  }

  emit(data) {
    this.onmessage?.({ data });
  }

  call(type, values = {}) {
    return this.bridge.postMessage({ ...values, type });
  }

  postMessage(data) {
    if (data.type === 'stop') {
      if (this.job) this.job.stopped = true;
      return;
    }
    this.queue = this.queue.then(() => this.handle(data)).catch(error => {
      this.job = null;
      this.emit({ type: 'error', detail: error.message });
    });
  }

  async snapshot(ticked = false) {
    const packet = await this.call('snapshot', this.view);
    let bytes;
    if (Uint8Array.fromBase64) bytes = Uint8Array.fromBase64(packet.bytes);
    else {
      const binary = atob(packet.bytes);
      bytes = new Uint8Array(binary.length);
      for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
    }
    const values = new Float32Array(bytes.buffer);
    const plantEnd = packet.plants * PLANT_STRIDE;
    const soilEnd = plantEnd + packet.grid * packet.grid * SOIL_STRIDE;
    const shrubEnd = soilEnd + packet.organs * SHRUB_STRIDE;
    this.emit({
      type: 'snapshot', grid: packet.grid, plants: values.subarray(0, plantEnd),
      soil: values.subarray(plantEnd, soilEnd), shrubs: values.subarray(soilEnd, shrubEnd),
      summary: values.subarray(shrubEnd), ticked,
    });
  }

  async handle(data) {
    switch (data.type) {
      case 'initialize': {
        const workers = await this.call('threads');
        this.emit({ type: 'ready', ...workers });
        await this.snapshot();
        break;
      }
      case 'conditions':
        await this.call('conditions', data);
        break;
      case 'workers': {
        const workers = await this.call('workers', data);
        this.emit({ type: 'threads', ...workers });
        break;
      }
      case 'advance':
        await this.call('advance', data);
        await this.snapshot(true);
        break;
      case 'view':
        this.view = { x: data.x, z: data.z, selected: data.selected };
        await this.snapshot();
        break;
      case 'reset':
        this.view = {};
        await this.call('reset', data);
        await this.snapshot();
        break;
      case 'sow': {
        const result = await this.call('sow', data);
        await this.snapshot();
        this.emit({ type: 'sown', count: result.count });
        break;
      }
      case 'jump':
        await this.jump(data.days);
        break;
    }
  }

  async jump(target) {
    const job = { days: 0, stopped: false };
    this.job = job;
    let batch = 48;
    let reported = 0;
    while (job.days < target && !job.stopped) {
      const days = Math.min(target - job.days, batch);
      const start = performance.now();
      await this.call('advance', { days });
      const now = performance.now();
      job.days += days;
      // Keep the native queue responsive to Stop while amortizing bridge calls.
      batch = Math.max(12, Math.min(256, Math.round(days * 42 / Math.max(1, now - start))));
      if (now - reported >= 120) {
        this.emit({ type: 'progress', days: job.days, target });
        reported = now;
      }
    }
    this.job = null;
    await this.snapshot(true);
    this.emit({ type: 'jump-done', days: job.days, stopped: job.stopped && job.days < target });
  }
}
