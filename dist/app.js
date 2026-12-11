import { MeadowScene } from './scene.js?v=17';
import { NativeSimulation } from './native.js?v=17';
import { plantId, plantOrigin, plantParent, MEAN_SNOW_DEPTH, PLANT_STRIDE as STRIDE, PLANT_HEADING, ROSE_PART, SHRUB_STRIDE, SNOW_DEPTH, SNOWFALL, SOIL_STRIDE, ROOT_SUCKER, WOODY_SEEDLING, WOOD_FIELDS } from './model-layout.js?v=17';

const icons = {
  sprout: '<path d="M12 21c0-6 0-10 5-14M12 15c-1-5-4-7-8-7 0 5 3 7 8 7M12 12c1-6 4-8 9-8-1 5-4 8-9 8M8 21h8"/>',
  reset: '<path d="M5 9a8 8 0 1 1 .3 6.8M5 4v5h5"/>',
  seed: '<path d="M19 5c-3-2-10 0-13 4-3 4-1 8 2 9 4 1 10-5 11-13Z"/><path d="M7 17c2-4 5-6 9-8"/>',
  ruler: '<path d="M4 14 14 4l6 6-10 10Z"/><path d="m11 7 2 2m1-5 2 2M8 10l2 2m-5 1 2 2"/>',
  terrain: '<path d="M3 17h18M4 14l5-5 4 4 2-2 5 3M16.5 8a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3Z"/>',
  walk: '<circle cx="13" cy="4.5" r="1.7"/><path d="m7 12 3-2 2-2 2 2 3 1m-5-3-1 6 3 2 1 4m-4-6-2 4-2 2"/>',
  layers: '<path d="m12 3 9 5-9 5-9-5 9-5Zm-9 9 9 5 9-5M3 16l9 5 9-5"/>',
  expand: '<path d="M9 4H4v5m11-5h5v5m0 6v5h-5M4 15v5h5"/>',
  collapse: '<path d="M4 9h5V4m11 5h-5V4m0 16v-5h5M4 15h5v5"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2.8v2.3m0 13.8v2.3M2.8 12h2.3m13.8 0h2.3M5.5 5.5l1.6 1.6m9.8 9.8 1.6 1.6m0-13-1.6 1.6m-9.8 9.8-1.6 1.6"/>',
  rain: '<path d="M4.2 14A3.8 3.8 0 0 1 6 6.9h1a5.2 5.2 0 0 1 10 .6h.5a3.5 3.5 0 0 1 1.9 6.4M8 15l-2 4m7-4-2 4m7-4-2 4"/>',
  snow: '<path d="M12 2v20M3.3 7l17.4 10M3.3 17 20.7 7M9 4l3 3 3-3M9 20l3-3 3 3M3.6 10.6l4.1-1.1-1.1-4.1m10.8 13.2-1.1-4.1 4.1-1.1M3.6 13.4l4.1 1.1-1.1 4.1M17.4 5.4l-1.1 4.1 4.1 1.1"/>',
  cloud: '<path d="M6.6 17a4.2 4.2 0 1 1 .2-8.4 5.4 5.4 0 0 1 10.1.9h.3a3.8 3.8 0 0 1 0 7.5H6.6Z"/>',
  focus: '<path d="M4 8V4h4m8 0h4v4m0 8v4h-4m-8 0H4v-4"/><circle cx="12" cy="12" r="3"/>',
  grass: '<path d="M3 20h18M12 20c0-7 0-12 3-16m-3 16C10 13 7 8 3 6m10 14c2-5 5-7 8-9M8 20c0-4-2-6-5-7"/>',
  flower: '<path d="M12 14v7m0-3c2-2 4-2 5-2m-5 3c-2-2-4-2-5-2"/><path d="M12 5c1-4 5-3 5 0 3 0 4 3 1 5 1 3-2 5-4 3-2 3-5 2-5-1-3 0-4-3-2-5-1-2 2-4 5-2Z"/><circle cx="12.6" cy="8.8" r="1.25"/>',
  drop: '<path d="M12 3c3.5 4.5 6 7.7 6 11a6 6 0 0 1-12 0c0-3.3 2.5-6.5 6-11Z"/><path d="M9 14.4c0 1.4.7 2.4 1.8 2.8"/>',
  sliders: '<path d="M4 7h5m4 0h7M4 12h10m4 0h2M4 17h3m4 0h9"/><circle cx="11" cy="7" r="2"/><circle cx="16" cy="12" r="2"/><circle cx="9" cy="17" r="2"/>',
  leaf: '<path d="M20 4c-6 0-12 2-14 7-1 4 1 7 5 7 5 0 8-6 9-14Zm-6 6-9 10"/>',
  thermo: '<path d="M9 13V5a3 3 0 0 1 6 0v8a5 5 0 1 1-6 0Zm3-5v9"/><circle cx="12" cy="17" r="1"/>',
  bee: '<ellipse cx="12" cy="14" rx="4.6" ry="5.8"/><path d="M9 8c-1.7-4-5.4-4-5.4-.7 0 2 1.8 3.8 4.5 4.6M15 8c1.7-4 5.4-4 5.4-.7 0 2-1.8 3.8-4.5 4.6M8 13h8m-7.7 3.3h7.4M10.5 8l-1-3m4 3 1-3"/>',
  worm: '<path d="M3 13c1.6 4.7 4.7 5 6.9.8l2.1-4c2.5-4.5 5.1-4 6.6 1.1l1 3.3M7 16l.8 2.1m4.2-6 2 .9m-.7-4.5 2 .6"/><path d="M19.5 14.2c.5 1.6 1.8 1.5 2 .4.2-.8-.2-1.9-.6-3"/>',
  microbe: '<path d="M9 6c1.9-3.2 5.3-3 7.3.3l2.4 4c2 3.3-1 7-4.5 7-4.5 0-9-2-9-4.7 0-2.4 2.3-4 3.8-6.6Z"/><path d="m8 5-1-2m5 .7v-2m5.3 5 2-1m.2 5.4 2-.3m-4 5.8 1.5 2m-6.2-1.2-.3 2.6M7 16l-1.5 2m.2-7.7-2-.8M11 9h.1m4.6 2.5h.1m-5 2h.1"/>',
  play: '<path d="m9 5 11 7-11 7Z" fill="currentColor" stroke-width="1"/>',
  pause: '<path d="M9 5v14m6-14v14" stroke-width="2.6"/>',
  step: '<path d="m6 6 8 6-8 6Zm12 0v12"/>',
  time: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7v5l3 2"/>',
  chevron: '<path d="m6 9 6 6 6-6"/>',
  close: '<path d="m6 6 12 12M18 6 6 18"/>',
};

const $ = id => document.getElementById(id);
function setIcon(element, icon) {
  element.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true">${icons[icon]}</svg>`;
}
for (const el of document.querySelectorAll('[data-icon]')) setIcon(el, el.dataset.icon);

const kinds = [
  { name: 'Meadow grass', icon: 'grass', color: 'leaf-color', genes: [49, 57, 47, 42] },
  { name: 'Oxeye daisy', icon: 'flower', color: 'seed-color', genes: [46, 54, 64, 45] },
  { name: 'Red clover', icon: 'flower', color: 'bloom-color', genes: [56, 46, 48, 55] },
  { name: 'Dog rose', latin: 'Rosa canina', summary: 34, minGrid: 20, icon: 'flower', color: 'bloom-color', genes: [63, 62, 56, 46] },
  { name: 'European plum', latin: 'Prunus domestica', summary: 39, minGrid: 100, icon: 'sprout', color: 'bloom-color', genes: [51, 55, 58, 72] },
  { name: 'Common yew', latin: 'Taxus baccata', summary: 40, minGrid: 50, icon: 'leaf', color: 'leaf-color', genes: [74, 39, 45, 61] },
];
const stages = ['Seed', 'Seedling', 'Growing', 'Flowering', 'Setting seed', 'Dry litter', 'Dormant', 'Airborne seed', 'Developing seed head'];
const traitNames = ['Drought tolerance', 'Growth rate', 'Mature height', 'Pigment'];
const initialConditions = [62, 76, 13, 58];
const conditionIds = ['rainfall', 'sunlight', 'temperature', 'bees'];
const numbers = new Intl.NumberFormat();
const dateFormat = new Intl.DateTimeFormat('en', { month: 'long', day: 'numeric', timeZone: 'UTC' });
const percent = n => `${Math.round(n * 100)}%`;
const fmt = n => numbers.format(Math.round(n));

let scene;
let worker;
let ready = false;
let running = false;
let pending = false;
let jump = false;
let engineThreads;
let simulatedDaysDue = 0;
let daysPerSecond = +$('speed').value;
let lastFrame = performance.now();
let lastAdvance = -Infinity;
let lastViewCheck = -Infinity;
let sentView = { x: null, z: null, selected: 0 };
let plants;
let soil;
let shrubs;
let woodyPopulations = [];
let selected = null;
let selectedShrub = null;
let selectedSoil = null;
let selectedWood = null;
let placement = null;
let toastTimer;
let tab = 'environment';
let activeGrid = +$('patch-size').value;

const speciesList = $('species-list');
for (const [i, species] of kinds.entries()) {
  const el = document.createElement('div');
  el.className = 'species-item';
  el.innerHTML = `<span class="metric-icon ${species.color}"></span><div><div class="species-name">${species.name}</div><div class="species-count" id="population-${i}">—</div></div><div class="species-actions">${species.latin ? `<button type="button" id="inspect-species-${i}" aria-label="Inspect ${species.name.toLowerCase()}" hidden>Inspect</button>` : ''}<button type="button" data-sow aria-label="Sow ${species.name}">Sow</button></div>`;
  setIcon(el.firstElementChild, species.icon);
  if (species.latin) el.querySelector(`#inspect-species-${i}`).addEventListener('click', () => inspectFirst(i));
  el.querySelector('[data-sow]').addEventListener('click', () => openSow(i));
  speciesList.append(el);
}

function showTab(name) {
  tab = name;
  for (const current of ['environment', 'species']) {
    $(`${current}-tab`).setAttribute('aria-selected', String(name === current));
    $(`${current}-tab`).tabIndex = name === current ? 0 : -1;
    $(`${current}-pane`).hidden = name !== current;
  }
}
for (const name of ['environment', 'species']) {
  $(`${name}-tab`).addEventListener('click', () => showTab(name));
  $(`${name}-tab`).addEventListener('keydown', e => {
    if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key)) return;
    const next = e.key === 'Home' ? 'environment' : e.key === 'End' ? 'species' : name === 'environment' ? 'species' : 'environment';
    e.preventDefault();
    showTab(next);
    $(`${next}-tab`).focus();
  });
}
showTab(tab);

function slider(input, output, suffix) {
  const fraction = (+input.value - input.min) / (input.max - input.min);
  input.style.setProperty('--fill', percent(fraction));
  output.textContent = input.value + suffix;
}

function conditions() {
  return conditionIds.map((id, i) => +$(id).value / (i === 2 ? 1 : 100));
}

function changeConditions(send = true) {
  for (const [i, id] of conditionIds.entries()) slider($(id), $(`${id}-out`), i === 2 ? '°C' : '%');
  if (send && ready) worker.postMessage({ type: 'conditions', values: conditions() });
}

for (const id of conditionIds) $(id).addEventListener('input', () => changeConditions());
changeConditions(false);

function refreshRunState() {
  $('run-text').textContent = jump ? 'Fast-forwarding' : running ? 'Running' : ready ? 'Paused' : 'Loading simulation';
  $('run-state').classList.toggle('running', running || jump);
  const action = running ? 'Pause' : 'Play';
  $('play').setAttribute('aria-label', action);
  $('play').title = action;
  setIcon($('play').firstElementChild, running ? 'pause' : 'play');
  for (const id of ['play', 'step', 'jump', 'sow', 'reset', 'speed']) $(id).disabled = !ready || jump;
  $('cpu-threads').disabled = !ready || jump;
}

function setRunning(value) {
  running = value;
  simulatedDaysDue = 0;
  lastFrame = performance.now();
  refreshRunState();
}
refreshRunState();

function updateStats(summary) {
  $('grass-count').textContent = fmt(summary[6]);
  $('flower-count').textContent = fmt(summary[9]);
  $('seed-count').textContent = fmt(summary[10]);
  $('water-count').textContent = percent(summary[12]);
  $('water-count').title = 'Average soil moisture, as a fraction of modeled saturation';
  $('worm-count').textContent = fmt(summary[17]);
  $('worm-count').title = `${fmt(summary[24])} worms taken by visiting birds since the start`;
  const microbes = (summary[15] + summary[16]) / 2;
  $('microbes').textContent = microbes > .5 ? 'High' : microbes > .23 ? 'Moderate' : 'Low';
  $('microbes').title = `Fungal activity ${percent(summary[15])} · Bacterial activity ${percent(summary[16])}`;
  $('humus').textContent = percent(summary[13]);
  $('humus').title = 'Modeled organic matter index';
  for (const [id, index] of Object.entries({ landed: 20, germinated: 18, clones: 21, pollinations: 22, deaths: 19, birds: 24 })) {
    $(id).textContent = fmt(summary[index]);
  }
  for (const [i, species] of kinds.entries()) {
    const alive = summary[species.summary ?? 6 + i];
    const { seedlings, suckers } = woodyPopulations[i];
    const groups = [];
    if (seedlings || suckers) {
      groups.push(`${fmt(alive - seedlings - suckers)} established`);
      if (seedlings) groups.push(`${fmt(seedlings)} ${seedlings === 1 ? 'seedling' : 'seedlings'}`);
      if (suckers) groups.push(`${fmt(suckers)} root ${suckers === 1 ? 'sucker' : 'suckers'}`);
    }
    $(`population-${i}`).textContent = groups.length ? groups.join(' · ') : `${fmt(alive)} alive`;
  }

  const day = summary[0] % 365;
  $('viewport-date').textContent = $('date').textContent = dateFormat.format(new Date(Date.UTC(2025, 0, 1 + day)));
  $('viewport-year').textContent = $('year').textContent = `Year ${Math.floor(summary[0] / 365) + 1}`;
  $('today').style.left = percent(day / 365);
  const season = day < 59 ? 0 : day < 151 ? 1 : day < 243 ? 2 : day < 334 ? 3 : 4;
  document.querySelectorAll('.seasons > div').forEach((el, i) => el.classList.toggle('current', i === season));
  const snowfall = summary[SNOWFALL];
  const weather = snowfall > .1
    ? [summary[1] > .1 ? 'Rain and snow' : snowfall > 8 ? 'Heavy snow' : 'Snow', 'snow']
    : summary[1] > .1
    ? [summary[1] > 8 ? 'Heavy rain' : 'Rain', 'rain']
    : summary[2] < .40 ? ['Cloudy', 'cloud'] : ['Clear', 'sun'];
  if ($('weather').firstElementChild.dataset.icon !== weather[1]) {
    setIcon($('weather').firstElementChild, weather[1]);
    $('weather').firstElementChild.dataset.icon = weather[1];
  }
  $('weather-text').textContent = weather[0];
  $('weather-temp').textContent = `${Math.round(summary[3])}°C`;
  const details = [
    `${summary[1].toFixed(1)} mm rain`,
    snowfall > .1 && `${snowfall.toFixed(1)} mm snowfall (water equivalent)`,
    summary[MEAN_SNOW_DEPTH] > .001 && `${(summary[MEAN_SNOW_DEPTH] * 100).toFixed(1)} cm average snow depth`,
    `${summary[32].toFixed(1)} h daylight`,
    `${fmt(summary[5])} bee flower visits today`,
  ];
  $('weather').title = details.filter(Boolean).join(' · ');
}

function tell(message) {
  clearTimeout(toastTimer);
  $('toast').textContent = message;
  $('toast').hidden = false;
  toastTimer = setTimeout(() => { $('toast').hidden = true; }, 3600);
}

function failure(message) {
  ready = false;
  running = false;
  jump = false;
  refreshRunState();
  $('run-text').textContent = 'Simulation unavailable';
  $('scene-message').textContent = message;
  $('scene-message').hidden = false;
}

function inspectPlant() {
  if (selected === null || !plants) return;
  let p;
  for (let i = 0; i < plants.length; i += STRIDE) {
    if (plantId(plants, i) === selected) {
      p = plants.subarray(i, i + STRIDE);
      break;
    }
  }
  if (!p) {
    $('inspect').innerHTML = '<h2>Plant decomposed</h2><p>Click another plant to inspect it.</p>';
    return;
  }
  const origin = plantOrigin(p, 0) === 1 ? 'Rhizome spread' : plantOrigin(p, 0) === 2 ? 'Sown seed' : plantParent(p, 0) ? 'Naturally dispersed seed' : 'Initial meadow';
  const stage = stages[p[4]] + (p[4] === PLANT_HEADING ? ` (${percent(p[14])})` : '');
  $('inspect').innerHTML = `<h2>${kinds[p[3]].name}</h2>
    <p>${stage} · ${p[5]} days old<br>${origin} · Generation ${p[13]}</p>
    <div class="inspect-grid">${traitNames.map((name, i) => `<div>${name}<strong>${percent(p[8 + i])}</strong></div>`).join('')}</div>`;
}

function inspectSoil() {
  if (selectedSoil === null || !soil) return;
  const tile = soil.subarray(selectedSoil, selectedSoil + SOIL_STRIDE);
  const readings = [
    ['Moisture', tile[0]], ['Organic matter', tile[1]], ['Fungal activity', tile[2]], ['Bacterial activity', tile[3]], ['Nutrients', tile[5]],
    ['Canopy shade', tile[6]], ['Stem cover', tile[7]],
  ].map(([name, value]) => [name, percent(value)]);
  readings.push(['Snow depth', `${(tile[SNOW_DEPTH] * 100).toFixed(1)} cm`]);
  $('inspect').innerHTML = `<h2>Soil sample</h2><p>Values at the selected point.</p><div class="inspect-grid">${readings
    .map(([name, value]) => `<div>${name}<strong>${value}</strong></div>`).join('')}</div>`;
}

function inspectWood() {
  if (selectedWood === null || !shrubs) return;
  for (let i = 0; i < shrubs.length; i += SHRUB_STRIDE) {
    if (shrubs[i + 1] !== ROSE_PART.woodLitter || shrubs[i + 13] !== selectedWood) continue;
    const wood = shrubs.subarray(i, i + SHRUB_STRIDE);
    const length = Math.hypot(wood[17] - wood[14], wood[18] - wood[15], wood[19] - wood[16]);
    const traits = [['Wood remaining', wood[10]], ['Bark', wood[WOOD_FIELDS.bark]], ['Strength', wood[WOOD_FIELDS.strength]],
      ['Moisture', wood[WOOD_FIELDS.moisture]], ['Moss cover', wood[WOOD_FIELDS.moss]], ['Fungal colonization', wood[WOOD_FIELDS.fungi]]];
    const species = kinds[wood[20]].name;
    $('inspect').innerHTML = `<h2>Fallen wood</h2><p>${species} · ${length.toFixed(2)} m · ${fmt(wood[9])} days since fall</p>
      <div class="inspect-grid">${traits.map(([name, value]) => `<div>${name}<strong>${percent(value)}</strong></div>`).join('')}</div>`;
    return;
  }
  $('inspect').innerHTML = '<h2>Wood decomposed</h2><p>Click another piece of wood or a plant to inspect it.</p>';
}

function inspectShrub() {
  if (selectedShrub === null || !shrubs) return;
  let crown;
  const counts = Array(Object.keys(ROSE_PART).length).fill(0);
  const moss = [0, 0, 0, 0], barkCells = [0, 0, 0, 0];
  let height = 0;
  for (let i = 0; i < shrubs.length; i += SHRUB_STRIDE) {
    if (shrubs[i] !== selectedShrub) continue;
    const part = shrubs[i + 1];
    if (part === ROSE_PART.crown) crown = shrubs.subarray(i, i + SHRUB_STRIDE);
    if (part === ROSE_PART.moss) {
      const quadrant = Math.round(shrubs[i + 11] / (Math.PI / 2)) % 4;
      moss[quadrant] += shrubs[i + 10];
      barkCells[quadrant]++;
    }
    if (part === ROSE_PART.branch) height = Math.max(height, shrubs[i + 3], shrubs[i + 6]);
    if (part !== ROSE_PART.flower || shrubs[i + 10] >= 0.48) counts[part]++;
  }
  if (!crown) {
    $('inspect').innerHTML = '<h2>Plant decomposed</h2><p>Click another plant to inspect it.</p>';
    return;
  }
  const kind = crown[20];
  const species = kinds[kind];
  const details = [['Height', `${height.toFixed(2)} m`], ['Branches', counts[ROSE_PART.branch]], ['Root branches', counts[ROSE_PART.root]],
    [kind === 5 ? 'Needles' : 'Leaves', counts[ROSE_PART.leaf]]];
  if (kind !== 5) details.push(['Flowers', counts[ROSE_PART.flower]], [kind === 4 ? 'Plums' : 'Hips', counts[ROSE_PART.hip]]);
  details.push([kind === 5 ? 'Fallen needles' : 'Fallen leaves', crown[16]], ['Fallen wood pieces', counts[ROSE_PART.woodLitter]]);
  if (kind === 3) details.push(['New canes', fmt(crown[13])]);
  if (kind === 4) details.push(['New shoots', fmt(crown[13])], ['Fallen plums', counts[ROSE_PART.fruitLitter]]);
  if (crown[12] === 0) details.push(['Hydration', percent(crown[10])], ['Nitrogen supply', percent(crown[14])]);
  const bark = kind === 4 && barkCells[0]
    ? `<h3 class="inspect-group">Moss on lower bark</h3><div class="moss-readings">${[['North', 2], ['East', 1], ['South', 0], ['West', 3]].map(([side, index]) => `<div>${side}<strong>${percent(moss[index] / barkCells[index])}</strong></div>`).join('')}</div>
      <button class="button subtle inspect-bark" type="button" id="inspect-bark">View trunk</button>`
    : '';
  const stage = crown[12] > 0 ? ' · Dead' : crown[8] === ROOT_SUCKER ? ' · Root sucker' : crown[8] === WOODY_SEEDLING ? ' · Seedling' : kind === 4 && height < 2 ? ' · Sapling' : '';
  $('inspect').innerHTML = `<h2>${species.name}</h2><p><i>${species.latin}</i> · ${fmt(crown[9])} days old${stage}</p>
    ${bark}<div class="inspect-grid">${details.map(([name, value]) => `<div>${name}<strong>${typeof value === 'number' ? fmt(value) : value}</strong></div>`).join('')}</div>`;
  $('inspect-bark')?.addEventListener('click', () => {
    switchView('surface');
    scene.focusShrub(selectedShrub, true);
  });
}

function countWoodyPlants() {
  const populations = kinds.map(() => ({ seedlings: 0, suckers: 0, firstSeedling: null, firstEstablished: null }));
  for (let i = 0; i < shrubs.length; i += SHRUB_STRIDE) {
    if (shrubs[i + 1] !== ROSE_PART.crown || shrubs[i + 12] !== 0) continue;
    const population = populations[shrubs[i + 20]];
    if (shrubs[i + 8] !== 0) {
      if (shrubs[i + 8] === ROOT_SUCKER) population.suckers++;
      else population.seedlings++;
      population.firstSeedling ??= shrubs[i];
    } else {
      population.firstEstablished ??= shrubs[i];
    }
  }
  return populations;
}

function firstWoodyPlant(kind) {
  const population = woodyPopulations[kind];
  return population?.firstEstablished ?? population?.firstSeedling ?? null;
}

function inspectFirst(kind) {
  const id = firstWoodyPlant(kind);
  if (id === null) return;
  switchView('surface');
  scene.focusShrub(id);
  handlePick({ shrubId: id });
}

function clearInspection() {
  selected = selectedSoil = selectedShrub = selectedWood = null;
  scene?.selectPlant(null);
  $('inspect').innerHTML = '<h2>Inspect</h2><p>Click a plant or fallen wood.</p>';
}

function handlePick(point) {
  if (placement && point.x !== undefined) {
    worker.postMessage({ type: 'sow', ...placement, x: point.x, z: point.z });
    place(null);
  } else if (point.woodId !== undefined) {
    selected = selectedSoil = selectedShrub = null;
    selectedWood = point.woodId;
    scene.selectPlant(null);
    showTab('species');
    inspectWood();
  } else if (point.shrubId !== undefined) {
    selected = selectedSoil = selectedWood = null;
    selectedShrub = point.shrubId;
    scene.selectShrub(selectedShrub);
    showTab('species');
    inspectShrub();
  } else if (point.id !== undefined) {
    selected = point.id;
    selectedSoil = selectedShrub = selectedWood = null;
    scene.selectPlant(selected);
    showTab('species');
    inspectPlant();
  } else if (point.soilIndex !== undefined) {
    selectedSoil = point.soilIndex;
    selected = selectedShrub = selectedWood = null;
    scene.selectPlant(null);
    showTab('species');
    inspectSoil();
  }
}

function clock(now) {
  requestAnimationFrame(clock);
  const duration = Math.min(140, now - lastFrame);
  lastFrame = now;
  if (!ready || jump || document.hidden) return;
  if (activeGrid > 100 && !pending && now - lastViewCheck > 350) {
    lastViewCheck = now;
    const view = scene.detailCenter();
    const x = view ? Math.round(view.x) : null, z = view ? Math.round(view.z) : null;
    const id = selected ?? 0;
    if (sentView.x !== x || sentView.z !== z || sentView.selected !== id) {
      sentView = { x, z, selected: id };
      pending = true;
      worker.postMessage({ type: 'view', ...sentView });
    }
  }
  if (!running) return;
  simulatedDaysDue = Math.min(96, simulatedDaysDue + duration * daysPerSecond / 1000);
  if (!pending && simulatedDaysDue >= 1 && now - lastAdvance >= 80) {
    const days = Math.min(48, Math.floor(simulatedDaysDue));
    simulatedDaysDue -= days;
    lastAdvance = now;
    pending = true;
    worker.postMessage({ type: 'advance', days });
  }
}

function switchView(view) {
  if (!scene) return;
  for (const type of ['surface', 'walk', 'soil']) {
    $(type).classList.toggle('active', view === type);
    $(type).setAttribute('aria-pressed', String(view === type));
  }
  const walking = view === 'walk';
  if (view !== 'surface') place(null);
  $('soil-key').hidden = view !== 'soil';
  $('walk-controls').hidden = !walking;
  $('viewport').classList.toggle('walking', walking);
  const canvas = $('scene');
  const label = walking ? 'Meadow at eye level' : view === 'soil'
    ? 'Interactive soil map. Drag to orbit, scroll to zoom, or click to sample.'
    : 'Interactive 3D meadow. Drag to orbit, scroll to zoom, or click to inspect.';
  canvas.setAttribute('aria-label', label);
  if (walking) canvas.setAttribute('aria-describedby', 'walk-help');
  else canvas.removeAttribute('aria-describedby');
  scene.setView(view);
  if (walking) canvas.focus({ preventScroll: true });
}
$('surface').addEventListener('click', () => switchView('surface'));
$('walk').addEventListener('click', () => switchView('walk'));
$('soil').addEventListener('click', () => switchView('soil'));
$('camera').addEventListener('click', () => scene?.resetCamera());

function updateExpand(expanded) {
  const action = expanded ? 'Exit expanded view' : 'Expand meadow view';
  $('expand').setAttribute('aria-label', action);
  $('expand').title = action;
  setIcon($('expand').firstElementChild, expanded ? 'collapse' : 'expand');
}

$('expand').addEventListener('click', async () => {
  const viewport = $('viewport');
  if (document.fullscreenElement === viewport) {
    await document.exitFullscreen();
  } else if (viewport.classList.contains('expanded')) {
    viewport.classList.remove('expanded');
    updateExpand(false);
  } else {
    try {
      await viewport.requestFullscreen();
    } catch {
      viewport.classList.add('expanded');
      updateExpand(true);
    }
  }
});
document.addEventListener('fullscreenchange', () => updateExpand(document.fullscreenElement === $('viewport')));

$('play').addEventListener('click', () => setRunning(!running));
$('step').addEventListener('click', () => {
  setRunning(false);
  pending = true;
  worker.postMessage({ type: 'advance', days: 1 });
});
function changeSpeed() {
  daysPerSecond = +$('speed').value;
  simulatedDaysDue %= 1;
  $('speed').title = `${daysPerSecond} simulated ${daysPerSecond === 1 ? 'day' : 'days'} per second`;
}
$('speed').addEventListener('change', changeSpeed);
changeSpeed();

for (const closer of document.querySelectorAll('[data-close]')) {
  closer.addEventListener('click', () => {
    const dialog = closer.closest('dialog');
    if (dialog.id === 'jump-dialog' && jump) worker.postMessage({ type: 'stop' });
    else dialog.close();
  });
}
$('reset').addEventListener('click', () => {
  $('patch-size').value = activeGrid;
  $('reset-dialog').showModal();
});
function resetPatch(empty) {
  setRunning(false);
  clearInspection();
  place(null);
  if (!empty) {
    for (const [i, id] of conditionIds.entries()) $(id).value = initialConditions[i];
    changeConditions(false);
  }
  sentView = { x: null, z: null, selected: 0 };
  pending = true;
  scene.resetRun(empty);
  worker.postMessage({ type: 'reset', values: conditions(), empty, grid: +$('patch-size').value });
  switchView('surface');
  scene.resetCamera();
  showTab('environment');
  $('reset-dialog').close();
  tell(empty ? 'Patch cleared. Sow seeds to begin.' : 'Meadow reset');
}
$('confirm-reset').addEventListener('click', () => resetPatch(false));
$('start-empty').addEventListener('click', () => resetPatch(true));

function renderGenomes() {
  const parent = $('genome-controls');
  const genes = kinds[+$('seed-species').value].genes;
  parent.innerHTML = '';
  for (const [i, name] of traitNames.entries()) {
    const label = document.createElement('label');
    label.className = 'slider-row';
    label.innerHTML = `<span class="slider-label">${name}</span><output for="gene-${i}"></output><input id="gene-${i}" type="range" min="0" max="100" value="${genes[i]}" aria-label="${name}">`;
    const input = label.lastElementChild;
    const output = label.querySelector('output');
    input.addEventListener('input', () => { genes[i] = +input.value; slider(input, output, '%'); });
    slider(input, output, '%');
    parent.append(label);
  }
}
function openSow(species) {
  if (!ready || jump) return;
  if ((kinds[species].minGrid ?? 0) > activeGrid) {
    const width = kinds[species].minGrid * .12;
    tell(`${kinds[species].name} needs a patch at least ${width} × ${width} m.`);
    return;
  }
  $('seed-species').value = species;
  renderGenomes();
  $('sow-dialog').showModal();
}
$('sow').addEventListener('click', () => openSow(+$('seed-species').value));
$('seed-species').addEventListener('change', renderGenomes);

function seedOrder() {
  const amount = $('seed-amount');
  if (!amount.reportValidity()) return null;
  const species = +$('seed-species').value;
  return { species, count: +amount.value, genes: kinds[species].genes.map(n => n / 100) };
}

function place(order) {
  placement = order;
  scene?.setPlacement(order !== null);
  $('scene-message').hidden = order === null;
  if (order) $('scene-message').textContent = 'Click the patch to sow. Esc cancels.';
}
$('broadcast').addEventListener('click', () => {
  const order = seedOrder();
  if (!order) return;
  place(null);
  worker.postMessage({ type: 'sow', ...order });
  $('sow-dialog').close();
});
$('place-seeds').addEventListener('click', () => {
  const order = seedOrder();
  if (!order) return;
  $('sow-dialog').close();
  switchView('surface');
  place(order);
  $('scene').focus();
});
document.addEventListener('keydown', e => {
  if (e.key === 'Escape' && placement) place(null);
  if (e.key === 'Escape' && $('viewport').classList.contains('expanded')) {
    $('viewport').classList.remove('expanded');
    updateExpand(false);
  }
});

$('jump').addEventListener('click', () => {
  $('jump-progress').hidden = true;
  $('jump-dialog').showModal();
});
$('jump-dialog').addEventListener('cancel', e => {
  if (!jump) return;
  e.preventDefault();
  worker.postMessage({ type: 'stop' });
});

function reportProgress(days, target) {
  $('progress').value = days / target * 100;
  const hardware = engineThreads ? ` · ${engineThreads} CPU ${engineThreads === 1 ? 'thread' : 'threads'}` : '';
  $('progress-text').textContent = `${fmt(days)} of ${fmt(target)} days${hardware}`;
}

function updateThreads({ threads, available }) {
  if (!threads) return;
  engineThreads = threads;
  const select = $('cpu-threads');
  if (!select.length) {
    for (let count = 1; count <= available; count++) {
      select.add(new Option(String(count), String(count)));
    }
  }
  select.value = String(threads);
  $('cpu-settings').hidden = false;
}
$('cpu-threads').addEventListener('change', event => {
  worker.postMessage({ type: 'workers', threads: +event.target.value });
});

for (const option of document.querySelectorAll('[data-days]')) {
  option.addEventListener('click', () => {
    const days = +option.dataset.days;
    jump = true;
    scene.fastForward = true;
    setRunning(false);
    $('jump-progress').hidden = false;
    reportProgress(0, days);
    for (const el of document.querySelectorAll('[data-days]')) el.disabled = true;
    worker.postMessage({ type: 'jump', days });
  });
}
$('stop-jump').addEventListener('click', () => worker.postMessage({ type: 'stop' }));

try {
  scene = new MeadowScene($('scene'), handlePick, activeGrid);
  $('scene').addEventListener('webglcontextlost', e => {
    e.preventDefault();
    failure('The 3D renderer lost its connection. Reload the page to resume.');
  });
  const native = globalThis.webkit?.messageHandlers?.meadow;
  worker = native ? new NativeSimulation(native) : new Worker('./worker.js?v=17', { type: 'module' });
  worker.onerror = error => failure(`The simulation worker stopped. ${error.message || 'Reload the page to resume.'}`);
  worker.onmessage = ({ data }) => {
    switch (data.type) {
      case 'ready':
        updateThreads(data);
        ready = true;
        refreshRunState();
        break;
      case 'threads':
        updateThreads(data);
        break;
      case 'snapshot':
        pending = false;
        plants = data.plants;
        soil = data.soil;
        shrubs = data.shrubs;
        woodyPopulations = countWoodyPlants();
        if (activeGrid !== data.grid) {
          activeGrid = data.grid;
          scene.setGrid(activeGrid);
          const dimension = Number((activeGrid * .12).toFixed(1));
          $('patch-dimensions').textContent = `${dimension} × ${dimension} m`;
        }
        for (let kind = 3; kind < kinds.length; kind++) {
          $(`inspect-species-${kind}`).hidden = firstWoodyPlant(kind) === null;
          $('seed-species').options[kind].disabled = activeGrid < kinds[kind].minGrid;
        }
        if ($('seed-species').selectedOptions[0]?.disabled) $('seed-species').value = '0';
        scene.setData(plants, soil, shrubs, data.summary, data.ticked);
        updateStats(data.summary);
        inspectPlant();
        inspectSoil();
        inspectShrub();
        inspectWood();
        break;
      case 'progress':
        reportProgress(data.days, data.target);
        break;
      case 'jump-done':
        jump = false;
        scene.fastForward = false;
        $('jump-dialog').close();
        for (const el of document.querySelectorAll('[data-days]')) el.disabled = false;
        refreshRunState();
        tell(data.stopped ? `Stopped after ${fmt(data.days)} days` : `Advanced ${fmt(data.days)} days`);
        break;
      case 'sown':
        tell(data.count === 0 ? 'No space for more seeds here.' : `Sowed ${fmt(data.count)} ${data.count === 1 ? 'seed' : 'seeds'}`);
        break;
      case 'error':
        console.error(data.detail);
        scene.fastForward = false;
        failure('The simulation stopped. Reload the page to try again.');
        $('jump-dialog').close();
        break;
      default:
        break;
    }
  };
  requestAnimationFrame(clock);
} catch (error) {
  console.error(error);
  failure('The 3D view requires a browser with WebGL 2 enabled.');
}
