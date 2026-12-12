import * as T from './vendor/three.module.min.js';
import { plantId, plantOrigin, plantParent, MEAN_SNOW_DEPTH, PLANT_STRIDE as STRIDE, PLANT_HEADING, ROSE_PART, SHRUB_STRIDE, SNOW_DEPTH, SNOWFALL, SOIL_STRIDE, WOOD_FIELDS } from './model-layout.js?v=18';
import { Landscape, WalkLens } from './landscape.js?v=18';
import { flowerStem, spentHead, grassPanicle } from './field-model.js?v=18';
import { SnowCover, Snowfall, catchSnow } from './snow.js?v=18';
import { roseLeaf, roseFlower, roseHip } from './rose-model.js?v=12';
import { yewSpray, simpleLeaf, plumSpray, plumSpur, plumBend, plumBlossom, plumFruit, plumTrunk, taperedWood, mossTuft } from './woody-model.js?v=18';
import { fallenWoodGeometry, bracketGeometry, littleMushroomGeometry } from './deadwood-model.js?v=12';

const SIZE = 2.4;
const HALF = SIZE / 2;
const MAX_PLANTS = 38750;
const MAX_RAIN_DROPS = 1700;
const BASE_GRID = 20;
const initialAngle = -0.48;
const initialElevation = 0.62;
const orbitFov = 37;
const walkFov = 59;
const eyeHeight = 1.62;
const walkSpeed = 1.35;
const walkDirections = {
  KeyW: 'forward', ArrowUp: 'forward', KeyS: 'back', ArrowDown: 'back',
  KeyA: 'left', ArrowLeft: 'left', KeyD: 'right', ArrowRight: 'right',
};
const livingFoliage = new T.Color('#86a447');
const dryFoliage = new T.Color('#b29a70');
const cloverHue = new T.Color('#9a4d79');
const clearLight = new T.Color('#ffedd0');
const lowSun = new T.Color('#ffdaae');
const cloudLight = new T.Color('#dce5ee');
const white = new T.Color('#ffffff');
const transform = new T.Matrix4();
const translation = new T.Vector3();
const orientation = new T.Quaternion();
const angles = new T.Euler();
const dimensions = new T.Vector3();
const up = new T.Vector3(0, 1, 0);
const axisVector = new T.Vector3();
const woodCross = new T.Vector3();
const woodUp = new T.Vector3();
const woodNormal = new T.Vector3();
const outwards = new T.Vector3(0, 0, 1);

function randomSource(seed) {
  return () => {
    seed ^= seed << 13; seed ^= seed >>> 17; seed ^= seed << 5;
    return (seed >>> 0) / 4294967296;
  };
}

function hash(i) {
  i = Math.imul(i ^ (i >>> 16), 0x45d9f3b);
  i = Math.imul(i ^ (i >>> 16), 0x45d9f3b);
  return ((i ^ (i >>> 16)) >>> 0) / 4294967296;
}

function edgePoint(x, z) {
  const limit = 1.08;
  const r = 0.12;
  const dx = Math.max(0, Math.abs(x) - limit);
  const dz = Math.max(0, Math.abs(z) - limit);
  const sum = Math.hypot(dx, dz);
  return sum > r ? [
    Math.sign(x) * (Math.min(Math.abs(x), limit) + dx * r / sum),
    Math.sign(z) * (Math.min(Math.abs(z), limit) + dz * r / sum),
  ] : [x, z];
}

function groundY(x, z) {
  return 0.015 * Math.sin(x * 7 + z * 6.2) + 0.014 * Math.cos(x * 9.3 - z * 7.2)
    + 0.014 * Math.sin(z * 14 - x * 3)
    - 0.031 * (Math.max(Math.abs(x), Math.abs(z)) / HALF) ** 9;
}

function meshGeometry(positions, colors, indices, uv) {
  const geo = new T.BufferGeometry();
  geo.setAttribute('position', new T.Float32BufferAttribute(positions, 3));
  if (colors) geo.setAttribute('color', new T.Float32BufferAttribute(colors, 3));
  if (uv) geo.setAttribute('uv', new T.Float32BufferAttribute(uv, 2));
  if (indices) geo.setIndex(indices);
  geo.computeVertexNormals();
  return geo;
}

function valueField(w, h, rng) {
  const grid = Float32Array.from({ length: w * h }, rng);
  return (x, y) => {
    x = (x % w + w) % w; y = (y % h + h) % h;
    const a = Math.floor(x);
    const b = Math.floor(y);
    let u = x - a;
    let v = y - b;
    u *= u * (3 - 2 * u);
    v *= v * (3 - 2 * v);
    const c = (a + 1) % w;
    const d = (b + 1) % h;
    return (grid[a + b * w] * (1 - u) + grid[c + b * w] * u) * (1 - v)
      + (grid[a + d * w] * (1 - u) + grid[c + d * w] * u) * v;
  };
}

function earthTexture(side) {
  const canvas = document.createElement('canvas');
  canvas.width = side ? 2048 : 1024;
  canvas.height = side ? 256 : 1024;
  const ctx = canvas.getContext('2d');
  const image = ctx.createImageData(canvas.width, canvas.height);
  const rng = randomSource(side ? 5541 : 893909);
  const coarse = valueField(18, 18, rng);
  const rubble = valueField(93, 93, rng);
  const grain = valueField(256, 256, rng);
  const { width, height } = canvas;
  for (let row = 0; row < height; row++) {
    const y = row / height;
    for (let col = 0; col < width; col++) {
      const x = col / width;
      const broad = coarse(x * 17, y * 17);
      const fine = rubble(x * 85, y * 87);
      const detail = grain(x * 251, y * 251);
      const grit = rng();
      let r, g, b;
      if (side) {
        const depth = y + (broad - 0.5) * 0.15 + (fine - 0.5) * 0.07;
        const topsoil = 1 - T.MathUtils.smoothstep(depth, 0.18, 0.32);
        const base = T.MathUtils.smoothstep(depth, 0.87, 1.04);
        const ochre = T.MathUtils.smoothstep(depth, 0.28, 0.55) * (1 - base);
        r = 88 - topsoil * 32 - base * 20 + ochre * 20;
        g = 58 - topsoil * 22 - base * 10 + ochre * 11;
        b = 36 - topsoil * 12 - base * 2 + ochre * 3;
      } else {
        r = 82 + broad * 20;
        g = 62 + broad * 15 + fine * 7;
        b = 39 + broad * 10;
      }
      const offset = (broad - 0.5) * 27 + (fine - 0.5) * 42 + (detail - 0.5) * 24 + (grit - 0.5) * 25;
      const i = (row * width + col) * 4;
      image.data[i] = r + offset;
      image.data[i + 1] = g + offset * 0.78;
      image.data[i + 2] = b + offset * 0.58;
      image.data[i + 3] = 255;
    }
  }
  ctx.putImageData(image, 0, 0);
  const clusters = side ? 5800 : 9900;
  for (let i = 0; i < clusters; i++) {
    const x = rng() * width;
    const y = rng() * height;
    const w = 0.3 + rng() ** 2 * (side ? 4.8 : 6.8);
    const h = w * (0.21 + rng() * 0.65);
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(rng() * 3.14);
    ctx.fillStyle = rng() < 0.51 ? '#21170d77' : '#d7ba825e';
    ctx.beginPath();
    ctx.ellipse(0, 0, w, h, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  }
  const texture = new T.CanvasTexture(canvas);
  texture.colorSpace = T.SRGBColorSpace;
  return texture;
}

function terrain() {
  const tiles = 88;
  const positions = [];
  const uv = [];
  const indices = [];
  for (let z = 0; z <= tiles; z++) {
    for (let x = 0; x <= tiles; x++) {
      const [px, pz] = edgePoint(x / tiles * SIZE - HALF, z / tiles * SIZE - HALF);
      positions.push(px, groundY(px, pz), pz);
      uv.push(x / tiles, 1 - z / tiles);
      if (z < tiles && x < tiles) {
        const a = z * (tiles + 1) + x;
        const b = a + tiles + 1;
        indices.push(a, b, a + 1, a + 1, b, b + 1);
      }
    }
  }
  const topGeo = meshGeometry(positions, null, indices, uv);
  const boundary = [];
  for (let i = 0; i < tiles; i++) boundary.push(i);
  for (let i = 0; i < tiles; i++) boundary.push(i * (tiles + 1) + tiles);
  for (let i = 0; i < tiles; i++) boundary.push((tiles + 1) * tiles + tiles - i);
  for (let i = 0; i < tiles; i++) boundary.push((tiles - i) * (tiles + 1));
  boundary.push(boundary[0]);

  const sides = [];
  const sideUv = [];
  const sideIndices = [];
  const rings = [0, 0.04, 0.12, 0.23, 0.37, 0.51, 0.67, 0.80, 0.94, 1];
  for (let row = 0; row < rings.length; row++) {
    const layer = rings[row];
    for (let a = 0; a < boundary.length; a++) {
      const i = boundary[a] * 3;
      const x = positions[i];
      const z = positions[i + 2];
      const micro = 0.012 * Math.sin(x * 43 - z * 25.5 + layer * 20)
        + 0.012 * Math.sin(z * 117 + x * 87 + row * 5)
        + 0.015 * Math.sin(x * 13 + z * 14 - layer * 17);
      const f = 1 - 0.065 * layer ** 4 + Math.sin(layer * 3.14159) * (0.008 + micro);
      const lower = -0.51 + 0.025 * Math.sin(x * 9 + z * 8) + 0.014 * Math.sin(x * 21 - z * 16);
      sides.push(x * f, T.MathUtils.lerp(positions[i + 1], lower, layer), z * f);
      sideUv.push(a / (boundary.length - 1), 1 - layer);
      if (a < boundary.length - 1 && row < rings.length - 1) {
        const p = row * boundary.length + a;
        const q = p + boundary.length;
        sideIndices.push(p, p + 1, q, p + 1, q + 1, q);
      }
    }
  }
  const sideGeo = meshGeometry(sides, null, sideIndices, sideUv);
  const topMap = earthTexture(false);
  const sideMap = earthTexture(true);
  const top = new T.Mesh(topGeo, new T.MeshStandardMaterial({ map: topMap, roughness: 0.98, bumpMap: topMap, bumpScale: 0.019 }));
  const side = new T.Mesh(sideGeo, new T.MeshStandardMaterial({ color: '#f3e0bd', map: sideMap, roughness: 0.98, bumpMap: sideMap, bumpScale: 0.039, side: T.DoubleSide }));
  top.receiveShadow = side.receiveShadow = side.castShadow = true;
  return { top, side, topGeo };
}

function append(dest, geo, color, transform) {
  const g = geo;
  const offset = dest.p.length / 3;
  dest.index ??= [];
  const count = g.index?.count ?? g.getAttribute('position').count;
  for (let j = 0; j < count; j++) dest.index.push(offset + (g.index ? g.index.getX(j) : j));
  const a = g.getAttribute('position');
  const c = g.getAttribute('color');
  const vec = new T.Vector3();
  for (let j = 0; j < a.count; j++) {
    vec.fromBufferAttribute(a, j);
    if (transform) vec.applyMatrix4(transform);
    dest.p.push(vec.x, vec.y, vec.z);
    if (c) dest.c.push(c.getX(j), c.getY(j), c.getZ(j));
    else dest.c.push(color.r, color.g, color.b);
  }
}

function complete(mesh) { return meshGeometry(mesh.p, mesh.c, mesh.index); }

function blade(height, width, curve, direction, originX, originZ, leafKind = 0, segments = 7) {
  const p = [], c = [], ix = [];
  const color = new T.Color();
  const cos = Math.cos(direction), sin = Math.sin(direction);
  for (let i = 0; i <= segments; i++) {
    const t = i / segments;
    const v = t ** 1.65 * curve;
    const w = width * ((1 - t) ** .80) * (0.58 + 0.80 * Math.sin(t * 2.6)) + 0.0005;
    for (let j = -1; j <= 1; j++) {
      const u = j * w * Math.cos(t * (1.04 + .51 * Math.sin(direction)));
      const y = height * (t - (leafKind ? 0.25 : 0.115 + .34 * curve) * t ** 3) + Math.abs(u) * 0.23;
      p.push(originX + v * cos + u * sin, y, originZ + v * sin - u * cos);
      const l = 0.17 + 0.91 * t ** 0.74 + (j === 0 ? 0.092 : -0.018);
      color.setRGB(l * (0.90 + t * 0.08), l, l * 0.77);
      c.push(color.r, color.g, color.b);
    }
    if (i === segments) continue;
    for (let j = 0; j < 2; j++) {
      const a = i * 3 + j;
      ix.push(a, a + 3, a + 1, a + 1, a + 3, a + 4);
    }
  }
  return meshGeometry(p, c, ix);
}

function oxeyeRosette() {
  const positions = [], colors = [], indices = [];
  for (let leaf = 0; leaf < 6; leaf++) {
    const yaw = leaf * 2.4, length = .55 + .38 * hash(leaf + 47);
    const start = positions.length / 3;
    for (let row = 0; row <= 6; row++) {
      const t = row / 6;
      const width = length * (.018 + .19 * Math.sin(Math.PI * t) * t) * (row % 2 ? .88 : 1);
      const y = length * (.30 * Math.sin(t * 2.7) + .10 * t);
      for (const j of [-1, 0, 1]) {
        positions.push(length*t*Math.cos(yaw) - j*width*Math.sin(yaw), y + .08*width*Math.abs(j),
          length*t*Math.sin(yaw) + j*width*Math.cos(yaw));
        const shade = .53 + .27*t + (j === 0 ? .13 : 0);
        colors.push(shade*.83, shade, shade*.64);
      }
      if (row < 6) for (let k=0; k<2; k++) {
        const a=start+row*3+k;
        indices.push(a,a+1,a+3,a+1,a+4,a+3);
      }
    }
  }
  return meshGeometry(positions, colors, indices);
}

function grassGeo(index, segments = 7) {
  const rng = randomSource(737 + index * 38);
  const dest = { p: [], c: [] };
  for (let j = 0; j < (segments < 5 ? 4 : 5); j++) {
    const height = j === 0 ? 1.09 : 0.42 + rng() * 0.51;
    const tilt = j === 0 ? 0.16 + rng() * 0.43 : 0.32 + rng() * 0.62;
    append(dest, blade(height, (0.012 + rng() * 0.017) * (segments < 5 ? 1.19 : 1), tilt, j * 2.4 + rng(), (rng() - 0.5) * 0.045, (rng() - 0.5) * 0.045, 0, segments));
  }
  return complete(dest);
}

function pose(x, y, z, sx = 1, sy = 1, sz = 1, rx = 0, ry = 0, rz = 0) {
  return transform.compose(translation.set(x, y, z),
    orientation.setFromEuler(angles.set(rx, ry, rz, 'XYZ')), dimensions.set(sx, sy, sz));
}

function axisPose(a, b, radius, lengthScale = 1.02, baseOverlap = 0) {
  axisVector.set(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
  const length = Math.max(.001, axisVector.length());
  axisVector.divideScalar(length);
  translation.set((a[0] + b[0]) * .5, (a[1] + b[1]) * .5, (a[2] + b[2]) * .5);
  // Set the base into its supporting wood at a bend. The terminal end stays at its bud.
  const overlap = Math.min(baseOverlap, .4 * length);
  if (overlap) translation.addScaledVector(axisVector, -.5 * overlap);
  return transform.compose(translation, orientation.setFromUnitVectors(up, axisVector),
    dimensions.set(radius, length * lengthScale + overlap, radius));
}

function woodPose(a, b, radius, depth) {
  axisVector.set(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
  const length = axisVector.length();
  if (length < .001) axisVector.set(0, 1, 0);
  else axisVector.divideScalar(length);
  woodCross.crossVectors(axisVector, up);
  if (woodCross.lengthSq() < .000001) woodCross.set(1, 0, 0);
  else woodCross.normalize();
  woodUp.crossVectors(woodCross, axisVector).normalize();
  return transform.makeBasis(woodCross, axisVector, woodUp)
    .scale(dimensions.set(radius, Math.max(.001, length), depth))
    .setPosition((a[0] + b[0]) * .5, (a[1] + b[1]) * .5, (a[2] + b[2]) * .5);
}

function daisyHead(compact) {
  const dest = { p: [], c: [] };
  const ball = compact ? new T.SphereGeometry(1, 8, 4) : new T.SphereGeometry(1, 14, 7);
  const steps = compact ? 2 : 6;
  append(dest, ball, new T.Color('#75813d'), pose(0, -0.024, 0, .24, .12, .24));
  const rng = randomSource(4587);
  for (let i = 0; i < 17; i++) {
    const theta = (i + rng() * 0.4) * Math.PI * 2 / 17;
    const ct = Math.cos(theta), st = Math.sin(theta);
    const width = 0.083 + rng() * 0.063;
    const length = 0.59 + rng() * 0.21;
    const p = [], c = [], ix = [];
    for (let j = 0; j <= steps; j++) {
      const u = j / steps;
      const rad = 0.18 + length * u;
      const w = Math.max(0.013, Math.sin((0.08 + 0.88 * u) * Math.PI) ** 0.73 * width);
      for (let k = -1; k <= 1; k++) {
        const y = 0.01 - 0.18 * u * u + Math.abs(k) * u * 0.040 + (rng() - 0.5) * 0.012;
        p.push(ct * rad + st * w * k, y, st * rad - ct * w * k);
        const channel = 0.78 + u * 0.17 - Math.abs(k) * 0.05;
        c.push(channel + 0.02, channel, channel * (0.87 + u * 0.12));
      }
      if (j < steps) for (let k = 0; k < 2; k++) {
        const a = j * 3 + k;
        ix.push(a, a + 3, a + 1, a + 1, a + 3, a + 4);
      }
    }
    append(dest, meshGeometry(p, c, ix));
  }
  append(dest, ball, new T.Color('#e4ac32'), pose(0, 0.027, 0, 0.265, 0.10, 0.265));
  if (compact) return complete(dest);
  const pollen = new T.IcosahedronGeometry(1, 0);
  for (let i = 0; i < 49; i++) {
    const r = Math.sqrt(i / 49) * 0.25;
    const theta = i * 2.39996;
    const y = 0.038 + 0.09 * Math.sqrt(1 - (r / 0.26) ** 2);
    const size = 0.018 + rng() * 0.012;
    append(dest, pollen, new T.Color(i % 3 === 0 ? '#f8cc51' : '#edb644'),
      pose(Math.cos(theta) * r, y, Math.sin(theta) * r, size, size * 0.95, size));
  }
  return complete(dest);
}

function cloverHead(compact) {
  const dest = { p: [], c: [] };
  const sphere = new T.IcosahedronGeometry(1, 1);
  append(dest, sphere, new T.Color('#6e514d'), pose(0, 0.12, 0, 0.49, 0.41, 0.5));
  const rng = randomSource(1064);
  const floret = compact ? new T.OctahedronGeometry(1) : new T.SphereGeometry(1, 5, 3);
  const count = compact ? 26 : 64;
  for (let i = 0; i < count; i++) {
    const h = i / count;
    const t = i * 2.39996;
    const r = 0.61 * Math.sin(Math.PI * (0.11 + h * 0.88)) ** 0.68;
    const x = r * Math.cos(t), z = r * Math.sin(t);
    const y = -0.08 + h * 0.66;
    const c = new T.Color().setHSL(0.887 + rng() * 0.056, 0.30 + rng() * 0.30, 0.33 + rng() * 0.23 + h * 0.10, T.SRGBColorSpace);
    append(dest, floret, c, pose(x, y, z, compact ? .137 : .089, .140 + rng() * .071, compact ? .141 : .104, 0.43 * Math.sin(t), t, -0.43 * Math.cos(t)));
    if (!compact && i % 3 === 0) append(dest, floret, new T.Color('#ce9bb7'), pose(x * 1.03, y + .093, z * 1.04, .05, .067, .066));
  }
  return complete(dest);
}

function foliageMaterial(coat = false) {
  const mat = new T.MeshStandardMaterial({ color: '#ffffff', vertexColors: true, side: T.DoubleSide, roughness: 0.81 });
  const shade = shader => {
    shader.fragmentShader = shader.fragmentShader.replace('#include <opaque_fragment>', `
      #if NUM_DIR_LIGHTS > 0
        float back = max(0., dot(-normal, directionalLights[0].direction));
        float halo = pow(max(0., dot(normalize(-vViewPosition), directionalLights[0].direction)), 5.);
        outgoingLight += diffuseColor.rgb * vec3(1.,.93,.52) *
          (back * (.085 + .26 * halo)) * min(vec3(2.), directionalLights[0].color);
      #endif
      #include <opaque_fragment>`);
  };
  if (!coat) {
    mat.onBeforeCompile = shade;
    mat.customProgramCacheKey = () => 'meadow-foliage';
    return mat;
  }
  const wind = { value: 0.3 };
  const time = { value: 0 };
  mat.userData.wind = wind;
  mat.userData.time = time;
  mat.onBeforeCompile = shader => {
    shade(shader);
    shader.uniforms.windStrength = wind;
    shader.uniforms.windTime = time;
    shader.vertexShader = 'uniform float windStrength; uniform float windTime;\n' + shader.vertexShader;
    shader.vertexShader = shader.vertexShader.replace('#include <begin_vertex>', `#include <begin_vertex>
      #ifdef USE_INSTANCING
        vec2 root = instanceMatrix[3].xz;
        float phase = root.x * 4.8 + root.y * 2.6;
        float wave = sin(windTime * 1.45 + phase) + 0.26 * sin(windTime * 3.3 + phase * 2.7);
        transformed.x += wave * windStrength * 0.066 * transformed.y * transformed.y;
        transformed.z += wave * windStrength * 0.034 * transformed.y * transformed.y;
      #endif`);
  };
  mat.customProgramCacheKey = () => 'meadow-wind';
  return mat;
}

function instanced(scene, geometry, material, capacity, shadow = true) {
  const mesh = new T.InstancedMesh(geometry, material, capacity);
  mesh.count = 0;
  mesh.castShadow = shadow;
  mesh.receiveShadow = true;
  mesh.frustumCulled = false;
  mesh.instanceMatrix.setUsage(T.DynamicDrawUsage);
  scene.add(mesh);
  return mesh;
}

function growInstanceBuffer(buffer) {
  const expanded = new T.InstancedBufferAttribute(new Float32Array(buffer.array.length * 2), buffer.itemSize);
  expanded.array.set(buffer.array);
  return expanded.setUsage(buffer.usage);
}

function groundScatter(parent, scale) {
  const rng = randomSource(80981);
  const stone = new T.IcosahedronGeometry(1, scale > 3 ? 0 : 1);
  const attr = stone.getAttribute('position');
  for (let i = 0; i < attr.count; i++) {
    const x = attr.getX(i), y = attr.getY(i), z = attr.getZ(i);
    const f = 1 + 0.21 * Math.sin(x * 13 + y * 7.1 - z * 4.13);
    attr.setXYZ(i, x * f, y * f, z * f);
  }
  stone.computeVertexNormals();
  const area = Math.min(25, scale * scale);
  const pebbleCount = Math.ceil(1250 * area);
  const mulch = instanced(parent, stone, new T.MeshStandardMaterial({ roughness: 0.98 }), pebbleCount, false);
  const color = new T.Color();
  const rockColors = ['#6a5740', '#8a775b', '#a28e71', '#726550', '#b7a98c', '#6e644e'];
  for (let i = 0; i < pebbleCount; i++) {
    const [x, z] = edgePoint((rng() * 2 - 1) * 1.18, (rng() * 2 - 1) * 1.18);
    const r = 0.003 + rng() ** 4 * 0.021;
    mulch.setMatrixAt(i, pose(x * scale, groundY(x, z) + r * .19, z * scale, r * (0.65 + rng() * 0.65),
      r * (0.25 + rng() * 0.30), r, rng() * 2, rng() * 6.283, rng() * .5));
    mulch.setColorAt(i, color.set(rockColors[Math.floor(rng() * rockColors.length)]));
  }
  mulch.count = pebbleCount;

  const dest = { p: [], c: [] };
  for (let i = 0; i < 265 * area; i++) {
    const [x, z] = edgePoint((rng() * 2 - 1) * 1.17, (rng() * 2 - 1) * 1.17);
    const r = 0.24 + rng() * 0.85;
    const geo = blade(0.018, 0.0025 + rng() * 0.0045, 0.022 + rng() * 0.065, rng() * 6.28, 0, 0);
    geo.deleteAttribute('color');
    append(dest, geo, color.setHSL(0.083 + rng() * .064, .20 + rng() * .27, .27 + rng() * .12, T.SRGBColorSpace),
      pose(x * scale, groundY(x, z) + 0.006, z * scale, r, r, r));
  }
  const leafLitter = new T.Mesh(complete(dest), foliageMaterial());
  leafLitter.receiveShadow = true;
  parent.add(leafLitter);
  return leafLitter;
}

function dropShadow() {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 256;
  const ctx = canvas.getContext('2d');
  const g = ctx.createRadialGradient(128, 128, 25, 128, 128, 123);
  g.addColorStop(0, '#313a2580');
  g.addColorStop(0.46, '#41493457');
  g.addColorStop(0.71, '#4d564333');
  g.addColorStop(1, '#59634a00');
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, 256, 256);
  const texture = new T.CanvasTexture(canvas);
  texture.colorSpace = T.SRGBColorSpace;
  const mesh = new T.Mesh(new T.PlaneGeometry(4.3, 3.9), new T.MeshBasicMaterial({ map: texture, transparent: true, depthWrite: false }));
  mesh.rotation.x = -Math.PI / 2;
  mesh.position.set(0.23, -0.557, -0.03);
  return mesh;
}

function coloredSoil(topGeo) {
  const geometry = topGeo.clone();
  const colors = new T.BufferAttribute(new Float32Array(geometry.getAttribute('position').count * 3), 3);
  geometry.setAttribute('color', colors);
  const mesh = new T.Mesh(geometry, new T.MeshStandardMaterial({ vertexColors: true, roughness: 0.94 }));
  mesh.position.y = 0.004;
  mesh.receiveShadow = true;
  return mesh;
}

function beeModel() {
  const bee = new T.Group();
  const matte = color => new T.MeshStandardMaterial({ color, roughness: 0.79 });
  const sphere = new T.SphereGeometry(1, 12, 8);
  const torso = new T.Mesh(sphere, matte('#d8992c'));
  torso.scale.set(.012, .011, .022);
  bee.add(torso);
  for (const z of [-.009, .004]) {
    const stripe = new T.Mesh(new T.TorusGeometry(.011, .0027, 4, 12), matte('#2a2319'));
    stripe.position.z = z;
    bee.add(stripe);
  }
  const head = new T.Mesh(sphere, matte('#251c15'));
  head.position.z = .019;
  head.scale.set(.008, .008, .009);
  bee.add(head);
  const wings = [];
  for (const side of [-1, 1]) {
    const wing = new T.Mesh(sphere, new T.MeshPhysicalMaterial({ color: '#faffef', transparent: true, opacity: 0.62, roughness: .34, depthWrite: false }));
    wing.position.set(.011 * side, .008, -.005);
    wing.scale.set(.020, .001, .009);
    wings.push(wing);
    bee.add(wing);
  }
  bee.visible = false;
  return { bee, wings };
}

function birdModel() {
  const bird = new T.Group();
  const geo = new T.SphereGeometry(1, 11, 7);
  const add = (color, position, scale) => {
    const mesh = new T.Mesh(geo, new T.MeshStandardMaterial({ color, roughness: 0.88 }));
    mesh.position.set(...position);
    mesh.scale.set(...scale);
    bird.add(mesh);
    return mesh;
  };
  add('#4a4233', [0, 0, -.016], [.031, .04, .073]);
  add('#a16a38', [0, -.016, .027], [.026, .028, .047]);
  add('#4a4133', [0, .024, .048], [.023, .022, .025]);
  add('#6b563d', [0, -.004, -.086], [.023, .011, .053]);
  const wings = [-1, 1].map(side => add('#746451', [.044 * side, .008, -.014], [.061, .008, .024]));
  const beak = new T.Mesh(new T.ConeGeometry(.011, .023, 5), new T.MeshStandardMaterial({ color: '#67482c' }));
  beak.rotation.x = Math.PI / 2;
  beak.position.set(0, .018, .078);
  bird.add(beak);
  bird.visible = false;
  return { bird, wings };
}

export class MeadowScene {
  constructor(canvas, onPick, grid) {
    this.canvas = canvas;
    this.onPick = onPick;
    this.scene = new T.Scene();
    this.landscape = new Landscape();
    this.scene.add(this.landscape);
    this.camera = new T.PerspectiveCamera(orbitFov, 1, .025, 100);
    this.angle = initialAngle;
    this.elevation = initialElevation;
    this.zoom = 1;
    this.center = new T.Vector3(0, 0.015, 0);
    this.orbitBookmark = null;
    this.walk = null;
    this.walkKeys = new Set();
    this.walkPointers = new Map();
    this.walkTrunks = [];
    this.walkLook = new T.Vector3();
    this.viewport = canvas.closest('.viewport');
    this.renderer = new T.WebGLRenderer({ canvas, alpha: true, antialias: true, powerPreference: 'high-performance' });
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 1.8));
    this.renderer.outputColorSpace = T.SRGBColorSpace;
    this.renderer.toneMapping = T.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.12;
    this.canUseLens = this.renderer.extensions.has('EXT_color_buffer_float');
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = T.PCFShadowMap;
    this.renderer.shadowMap.autoUpdate = false;
    this.renderer.shadowMap.needsUpdate = true;

    this.sun = new T.DirectionalLight('#fff0c6', 2.95);
    this.sun.position.set(-3.9, 6.2, 2.7);
    this.sun.castShadow = true;
    const shadow = this.sun.shadow;
    shadow.camera.left = shadow.camera.bottom = -2.3;
    shadow.camera.right = shadow.camera.top = 2.3;
    shadow.camera.near = .1;
    shadow.camera.far = 15;
    shadow.mapSize.set(2048, 2048);
    shadow.normalBias = 0.004;
    shadow.bias = -0.00015;
    shadow.radius = 2.6;
    this.ambient = new T.HemisphereLight('#e3efff', '#837254', 1.75);
    const fill = new T.DirectionalLight('#ffe9c6', 0.38);
    fill.position.set(2.5, 2.3, -3);
    this.contactShadow = dropShadow();
    this.scene.add(this.sun, this.ambient, fill, this.contactShadow);
    const floor = new T.Mesh(new T.PlaneGeometry(10, 10), new T.ShadowMaterial({ color: '#52604a', opacity: .235 }));
    floor.rotateX(-Math.PI / 2);
    floor.position.y = -0.551;
    floor.receiveShadow = true;
    this.shadowFloor = floor;
    this.scene.add(floor);

    const earth = terrain();
    this.earthTop = earth.top;
    this.earthSide = earth.side;
    this.scene.add(earth.top, earth.side);
    this.soilTop = coloredSoil(earth.topGeo);
    this.soilItems = new T.Group();
    this.soilItems.add(this.soilTop);
    this.scene.add(this.soilItems);

    this.surface = new T.Group();
    this.scene.add(this.surface);
    this.snowCover = new SnowCover(earth.topGeo);
    this.surface.add(this.snowCover);
    this.emptyRun = false;
    this.vegetation = new T.Group();
    this.surface.add(this.vegetation);
    this.windy = foliageMaterial(true);
    const botanical = foliageMaterial();
    // Batches share geometry but have independent bounds. Moving the camera
    // changes the detail of a tile without re-sampling the simulation.
    this.tileMaterials = [this.windy, this.windy, this.windy, this.windy, botanical, botanical, botanical];
    this.tileGeometry = [false, true].map(compact => [
      ...Array.from({ length: 4 }, (_, i) => grassGeo(i, compact ? 3 : 7)),
      grassPanicle(compact ? 6 : 15, randomSource(72345)),
      daisyHead(compact), cloverHead(compact),
    ]);
    this.fieldTiles = [];
    const culm = new T.CylinderGeometry(.0025, .0055, 1, 4);
    culm.translate(0, .5, 0);
    const sheath = new T.LatheGeometry([
      new T.Vector2(.004, -.19), new T.Vector2(.025, -.13), new T.Vector2(.029, -.055),
      new T.Vector2(.012, .022), new T.Vector2(.006, .038),
    ], 6);
    const grassStems = new T.MeshStandardMaterial({ roughness: .82 });
    this.grassCulm = instanced(this.vegetation, culm, grassStems, MAX_PLANTS);
    this.grassSheath = instanced(this.vegetation, sheath, grassStems, MAX_PLANTS);
    this.stems = [1, 2].map(kind => [false, true].map(dry =>
      Array.from({length: 8}, (_, i) => instanced(this.vegetation,
        flowerStem(kind, dry, i, randomSource(kind * 9739 + i * 737)), botanical, 480))));
    this.spent = [1, 2].map(kind => [false, true].map(stripped => instanced(this.vegetation,
      spentHead(kind === 1, stripped, randomSource(1131 + kind)), botanical, 1400)));
    this.flowerTip = new T.Vector3();
    this.flowerAnchors = new Float32Array(0);
    this.buds = instanced(this.vegetation, new T.IcosahedronGeometry(1, 1),
      new T.MeshStandardMaterial({ color: '#d4bd8c', roughness: 0.89 }), MAX_PLANTS);
    this.rosettes = instanced(this.vegetation, oxeyeRosette(), botanical, 3000);
    this.plantMeshes = [this.rosettes, this.grassCulm, this.grassSheath, ...this.stems.flat(2), ...this.spent.flat(), this.buds];
    this.air = instanced(this.surface, new T.IcosahedronGeometry(1, 0),
      new T.MeshStandardMaterial({ color: '#e5bd68', roughness: 0.73 }), 260, false);

    this.mark = new T.Mesh(new T.RingGeometry(.046, .050, 36),
      new T.MeshBasicMaterial({ color: '#fff4c2', side: T.DoubleSide, depthTest: false }));
    this.mark.rotation.x = -Math.PI / 2;
    this.mark.visible = false;
    this.mark.renderOrder = 3;
    this.scene.add(this.mark);

    this.roots = new T.LineSegments(new T.BufferGeometry(), new T.LineBasicMaterial({ color: '#f2e3b3', transparent: true, opacity: 0.53 }));
    this.soilItems.add(this.roots);
    this.worms = instanced(this.soilItems, this.wormGeometry(), new T.MeshStandardMaterial({ color: '#c79d92', roughness: .68 }), 2500, false);
    this.soilItems.visible = false;
    const hardwood = new T.MeshStandardMaterial({ roughness: 0.94 });
    const roseParts = foliageMaterial();
    const stemGeometry = new T.CylinderGeometry(.64, 1, 1, 7);
    const broadleaf = simpleLeaf();
    const needle = simpleLeaf(true);
    const plums = plumFruit();
    const fruitSkin = new T.MeshStandardMaterial({ roughness: .51 });
    const trunk = plumTrunk();
    const budwood = new T.MeshStandardMaterial({vertexColors: true, roughness: .87, side: T.DoubleSide});
    const petiole = new T.CylinderGeometry(.58, 1, 1, 4);
    const bareLeaf = new T.MeshStandardMaterial({ roughness: .94, side: T.DoubleSide });
    this.roseMeshes = {
      branch: instanced(this.surface, stemGeometry, hardwood, 9600),
      root: instanced(this.soilItems, stemGeometry, new T.MeshStandardMaterial({ roughness: .94 }), 3200, false),
      leaf: instanced(this.surface, roseLeaf(), roseParts, 2600),
      flower: instanced(this.surface, roseFlower(), roseParts, 660),
      hip: instanced(this.surface, roseHip(), roseParts, 1400),
      broadleaf: instanced(this.surface, broadleaf, roseParts, 1200),
      ...Object.fromEntries(Array.from({length: 4}, (_, i) =>
        ['spray' + i, instanced(this.surface, plumSpray(randomSource(6723 + i * 43), i === 3), roseParts, 2600)])),
      spur: instanced(this.surface, plumSpur(randomSource(3821)), budwood, 850),
      petiole: instanced(this.surface, petiole, hardwood, 10000, false),
      needle: instanced(this.surface, yewSpray(), roseParts, 24000),
      blossom: instanced(this.surface, plumBlossom(roseFlower()), roseParts, 2100),
      plum: instanced(this.surface, plums, fruitSkin, 2300),
      trunk: taperedWood(instanced(this.surface, new T.CylinderGeometry(1, 1, 1, 26, 5), trunk, 128)),
      shoot: taperedWood(instanced(this.surface, new T.CylinderGeometry(1, 1, 1, 8, 2), new T.MeshStandardMaterial({roughness: .78}), 1200)),
      winterBud: instanced(this.surface, new T.IcosahedronGeometry(1, 1), new T.MeshStandardMaterial({roughness: .81}), 550),
      moss: instanced(this.surface, mossTuft(randomSource(70197)),
        new T.MeshStandardMaterial({ vertexColors: true, roughness: .97, side: T.DoubleSide }), 8000, false),
    };
    for (const mesh of Object.values(this.roseMeshes)) mesh.userData.growInstances = true;

    const dryLeaves = new T.MeshStandardMaterial({ vertexColors: true, roughness: .96, side: T.DoubleSide });
    const litterLeaf = roseLeaf(true);
    const woodMaterial = new T.MeshStandardMaterial({ vertexColors: true, side: T.DoubleSide, roughness: .94 });
    this.branchSnow = {value: 0};
    for (const material of [trunk, hardwood, roseParts, this.roseMeshes.shoot.material, woodMaterial]) {
      catchSnow(material, this.branchSnow);
    }
    const fallenWood = Array.from({ length: 4 }, (_, stage) => fallenWoodGeometry(stage, randomSource(7601 + 1287 * stage)));
    const makeWood = counts => Object.fromEntries(fallenWood.map((geo, stage) =>
      [`wood${stage}`, instanced(this.surface, geo, woodMaterial, counts[stage])]));
    this.deadwoodLife = {
      moss: instanced(this.surface, this.roseMeshes.moss.geometry, this.roseMeshes.moss.material, 12000, false),
      brackets: instanced(this.surface, bracketGeometry(), woodMaterial, 3000),
      caps: instanced(this.surface, littleMushroomGeometry(), woodMaterial, 3500),
    };
    this.groundDebris = {
      leaf: instanced(this.surface, litterLeaf, dryLeaves, 10000, false),
      ...makeWood([8500, 8500, 4500, 4500]),
      broadleaf: instanced(this.surface, broadleaf, bareLeaf, 26000, false),
      needle: instanced(this.surface, needle, bareLeaf, 18000, false),
      fruit: instanced(this.surface, plums, fruitSkin, 1800, false),
    };
    this.fallingDebris = {
      leaf: instanced(this.surface, litterLeaf, dryLeaves, 2300, false),
      ...makeWood([2000, 1400, 160, 160]),
      broadleaf: instanced(this.surface, broadleaf, bareLeaf, 10000, false),
      needle: instanced(this.surface, needle, bareLeaf, 6000, false),
      fruit: instanced(this.surface, plums, fruitSkin, 800, false),
    };
    for (const mesh of [...this.plantMeshes, ...Object.values(this.groundDebris),
      ...Object.values(this.fallingDebris), ...Object.values(this.deadwoodLife)]) mesh.userData.growInstances = true;
    this.debrisStarts = new Map();
    this.fallingPieces = [];
    this.hasMovingDebris = false;
    this.debrisColor = new T.Color();
    this.northNeedle = document.getElementById('north-needle');
    this.compassVector = new T.Vector3();

    this.rain = new T.LineSegments(new T.BufferGeometry(), new T.LineBasicMaterial({ color: '#bfcfd1', transparent: true, opacity: .63, depthWrite: false }));
    this.rainPoints = new Float32Array(MAX_RAIN_DROPS * 6);
    this.rain.geometry.setAttribute('position', new T.BufferAttribute(this.rainPoints, 3));
    this.rain.frustumCulled = false;
    const rng = randomSource(626287);
    this.rainOffsets = Float32Array.from({ length: MAX_RAIN_DROPS * 3 }, rng);
    this.snowfall = new Snowfall(rng);
    this.rain.visible = false;
    this.visitor = beeModel();
    this.bird = birdModel();
    this.scene.add(this.rain, this.snowfall, this.visitor.bee, this.bird.bird);
    this.data = new Float32Array(0);
    this.soil = null;
    this.summary = null;
    this.airborne = [];
    this.airborneIds = new Set();
    this.highlight = null;
    this.shrubSelection = null;
    this.shrubs = new Float32Array(0);
    this.view = 'surface';
    this.placement = false;
    this.motion = !matchMedia('(prefers-reduced-motion: reduce)').matches;
    this.lastFrame = 0;
    this.snapshotTime = 0;
    this.ray = new T.Raycaster();
    this.groundPlane = new T.Plane(new T.Vector3(0, 1, 0), 0);
    this.vector = new T.Vector3();
    this.size = new T.Vector2(1, 1);
    this.drag = null;
    this.setGrid(grid);
    this.observer = new ResizeObserver(() => this.resize());
    this.observer.observe(canvas);
    this.controls();
    this.resize();
    requestAnimationFrame(t => this.frame(t));
  }

  tileField() {
    for (const { meshes } of this.fieldTiles) {
      for (const mesh of meshes) {
        mesh.removeFromParent();
        mesh.dispose();
      }
    }
    const side = this.tileSide = Math.min(6, Math.ceil(this.half * 2 / 3));
    const width = this.half * 2 / side;
    const capacity = Math.ceil(110000 / (side * side));
    this.fieldTiles = Array.from({length: side * side}, (_, i) => {
      const x = (i % side + .5) * width - this.half;
      const z = (Math.floor(i / side) + .5) * width - this.half;
      const center = new T.Vector3(x, .32, z);
      const meshes = this.tileMaterials.map((material, j) => {
        const mesh = instanced(this.vegetation, this.tileGeometry[0][j], material,
          Math.ceil(capacity * (j < 4 ? .30 : j === 4 ? .18 : .04)));
        mesh.userData.growInstances = true;
        mesh.frustumCulled = true;
        mesh.boundingSphere = new T.Sphere(center, width * Math.SQRT1_2 + 1.15);
        return mesh;
      });
      return { center, meshes, detail: 0 };
    });
    this.fieldMeshes = this.fieldTiles.flatMap(tile => tile.meshes);
  }

  setGrid(grid) {
    if (this.grid === grid) return;
    this.grid = grid;
    this.landscape.material.uniforms.halfWidth.value = grid * .06;
    this.scale = grid / BASE_GRID;
    this.half = HALF * this.scale;
    this.tileField();
    this.orbitBookmark = null;
    this.walk = null;
    this.walkTrunks = [];
    for (const mesh of [this.earthTop, this.earthSide, this.soilTop, this.snowCover]) {
      mesh.scale.set(this.scale, 1, this.scale);
      mesh.updateMatrixWorld();
    }
    const topMap = this.earthTop.material.map;
    const sideMap = this.earthSide.material.map;
    topMap.wrapS = topMap.wrapT = sideMap.wrapS = T.RepeatWrapping;
    topMap.repeat.set(this.scale, this.scale);
    sideMap.repeat.set(this.scale, 1);
    topMap.needsUpdate = sideMap.needsUpdate = true;
    this.contactShadow.scale.setScalar(this.scale);
    this.shadowFloor.scale.setScalar(this.scale);
    const shadow = this.sun.shadow;
    shadow.camera.left = shadow.camera.bottom = -2.3 * this.scale;
    shadow.camera.right = shadow.camera.top = 2.3 * this.scale;
    shadow.camera.far = 15 * this.scale;
    shadow.camera.updateProjectionMatrix();

    if (this.groundCover) {
      this.groundCover.removeFromParent();
      for (const mesh of this.groundCover.children) {
        mesh.dispose?.();
        mesh.geometry.dispose();
        mesh.material.dispose();
      }
    }
    this.groundCover = new T.Group();
    this.surface.add(this.groundCover);
    this.initialLitter = groundScatter(this.groundCover, this.scale);
    this.initialLitter.visible = !this.emptyRun;
    this.resetCamera();
  }

  heightAt(x, z) {
    return groundY(x / this.scale, z / this.scale);
  }

  soilCell(x, z) {
    const axis = v => Math.max(0, Math.min(this.grid - 1, Math.floor((v + this.half) / .12)));
    return (axis(x) + axis(z) * this.grid) * SOIL_STRIDE;
  }

  wormGeometry() {
    const points = Array.from({ length: 9 }, (_, i) => {
      const t = i / 8;
      return new T.Vector3((t - 0.5) * 0.13, 0.004 * Math.sin(t * Math.PI), Math.sin(t * 7.7) * 0.015);
    });
    return new T.TubeGeometry(new T.CatmullRomCurve3(points), 12, 0.004, 5, false);
  }

  resize() {
    const w = Math.max(1, this.canvas.clientWidth);
    const h = Math.max(1, this.canvas.clientHeight);
    this.size.set(w, h);
    this.renderer.setSize(w, h, false);
    this.updateCamera();
  }

  detailCenter() {
    if (this.view === 'walk') return this.walk;
    return this.scale / this.zoom <= 3.6 ? this.center : null;
  }

  updateCamera() {
    const aspect = this.size.x / this.size.y;
    const walking = this.view === 'walk';
    const fov = walking ? walkFov : orbitFov;
    const far = Math.max(100, this.scale * Math.max(12, 12 / aspect));
    if (this.camera.aspect !== aspect || this.camera.fov !== fov || this.camera.far !== far) {
      this.camera.far = far;
      this.camera.aspect = aspect;
      this.camera.fov = fov;
      this.camera.updateProjectionMatrix();
    }
    let bearing;
    if (walking) {
      const { x, z, yaw, pitch } = this.walk;
      const depth = this.soil?.[this.soilCell(x, z) + SNOW_DEPTH] ?? 0;
      const y = this.heightAt(x, z) + (this.walk.low ? .51 : eyeHeight) + depth * .82;
      this.camera.position.set(x, y, z);
      this.walkLook.set(
        x + Math.sin(yaw) * Math.cos(pitch),
        y + Math.sin(pitch),
        z + Math.cos(yaw) * Math.cos(pitch),
      );
      this.camera.lookAt(this.walkLook);
      bearing = yaw - Math.PI;
      const horizon = .5 + Math.tan(pitch) / (2 * Math.tan(walkFov * Math.PI / 360));
      this.viewport.style.setProperty('--walk-horizon', `${T.MathUtils.clamp(horizon, 0, 1) * 100}%`);
    } else {
      const range = Math.max(1.52, 1.92 / aspect, 1.81 * Math.sin(this.elevation)) * this.scale;
      const distance = range / (Math.tan(orbitFov * Math.PI / 360) * this.zoom);
      this.camera.position.set(
        this.center.x + Math.sin(this.angle) * Math.cos(this.elevation) * distance,
        Math.sin(this.elevation) * distance + this.center.y,
        this.center.z + Math.cos(this.angle) * Math.cos(this.elevation) * distance,
      );
      this.camera.lookAt(this.center);
    }
    this.camera.updateMatrixWorld();
    if (!walking) {
      this.compassVector.set(0, 0, -1).transformDirection(this.camera.matrixWorldInverse);
      bearing = Math.atan2(this.compassVector.x, this.compassVector.y);
    }
    this.northNeedle.style.transform = `rotate(${bearing}rad)`;
    for (const tile of this.fieldTiles) {
      const distance = tile.center.distanceTo(this.camera.position);
      const threshold = (walking ? 4.6 : 6.2) + this.half / this.tileSide;
      const detail = +(distance > threshold + (tile.detail ? 0 : .65));
      if (tile.detail === detail) continue;
      tile.detail = detail;
      tile.meshes.forEach((mesh, j) => { mesh.geometry = this.tileGeometry[detail][j]; });
      this.renderer.shadowMap.needsUpdate = true;
    }
  }

  resetCamera() {
    this.walkKeys.clear();
    this.walkPointers.clear();
    this.drag = null;
    if (this.view === 'walk') {
      const distance = this.half * .91;
      this.viewport.querySelector('#crouch').setAttribute('aria-pressed', 'false');
      this.walk = {
        x: Math.sin(initialAngle) * distance,
        z: Math.cos(initialAngle) * distance,
        yaw: initialAngle + Math.PI,
        pitch: -Math.atan2(eyeHeight - Math.min(1.13, distance * .25), distance),
        low: false,
      };
      this.moveWalk(0, 0);
    } else {
      this.angle = this.view === 'soil' ? -0.37 : initialAngle;
      this.elevation = this.view === 'soil' ? .96 : initialElevation;
      this.zoom = 1;
      this.center.set(0, this.view === 'soil' ? .015 : -.105 * this.scale, 0);
      this.updateCamera();
    }
  }

  setView(view) {
    if (view === this.view) return;
    if (this.view === 'surface') {
      this.orbitBookmark = { angle: this.angle, elevation: this.elevation, zoom: this.zoom, center: this.center.clone() };
    }
    this.walkKeys.clear();
    this.walkPointers.clear();
    this.drag = null;
    this.view = view;
    const soil = view === 'soil';
    this.landscape.visible = view === 'walk';
    this.scene.fog = this.landscape.visible ? this.landscape.fog : null;
    this.earthSide.visible = this.shadowFloor.visible = this.contactShadow.visible = !this.landscape.visible;
    this.surface.visible = this.earthTop.visible = !soil;
    this.soilItems.visible = soil;
    this.mark.visible = (this.highlight !== null || this.shrubSelection !== null) && !soil;
    this.rain.visible = !soil && this.summary?.[1] > .1;
    this.snowfall.visible = !soil && this.summary?.[SNOWFALL] > .1;
    if (view === 'walk' && this.walk) {
      this.moveWalk(0, 0);
    } else if (view === 'surface' && this.orbitBookmark) {
      const { angle, elevation, zoom, center } = this.orbitBookmark;
      Object.assign(this, { angle, elevation, zoom });
      this.center.copy(center);
      this.updateCamera();
    } else {
      this.resetCamera();
    }
    if (view !== 'walk' && this.lens) {
      this.lens.target.dispose();
      this.lens.screen.geometry.dispose();
      this.lens.screen.material.dispose();
      this.lens = null;
    }
    if (soil && this.soil) this.drawSoil();
    this.renderer.shadowMap.needsUpdate = true;
  }

  crouch() {
    if (this.view !== 'walk') return;
    this.walk.low = !this.walk.low;
    this.viewport.querySelector('#crouch').setAttribute('aria-pressed', String(this.walk.low));
    this.updateCamera();
    this.canvas.focus({preventScroll: true});
  }

  moveWalk(forward, sideways) {
    const walk = this.walk;
    const sin = Math.sin(walk.yaw), cos = Math.cos(walk.yaw);
    let x = walk.x + forward * sin - sideways * cos;
    let z = walk.z + forward * cos + sideways * sin;
    const insetScale = (this.half - .18) / HALF;
    for (const trunk of this.walkTrunks) {
      const dx = x - trunk.x, dz = z - trunk.z;
      const separation = Math.hypot(dx, dz);
      if (separation < trunk.radius) {
        const bearing = separation > .001 ? Math.atan2(dx, dz) : walk.yaw + Math.PI;
        x = trunk.x + Math.sin(bearing) * trunk.radius;
        z = trunk.z + Math.cos(bearing) * trunk.radius;
      }
    }
    const bounded = edgePoint(x / insetScale, z / insetScale);
    walk.x = bounded[0] * insetScale;
    walk.z = bounded[1] * insetScale;
    this.updateCamera();
  }

  advanceWalk(seconds) {
    if (this.walkKeys.size === 0 && this.walkPointers.size === 0) return;
    const directions = new Set([...this.walkKeys].map(key => walkDirections[key]));
    for (const direction of this.walkPointers.values()) directions.add(direction);
    const forward = Number(directions.has('forward')) - Number(directions.has('back'));
    const sideways = Number(directions.has('right')) - Number(directions.has('left'));
    const magnitude = Math.hypot(forward, sideways);
    if (magnitude) {
      const distance = walkSpeed * seconds / magnitude;
      this.moveWalk(forward * distance, sideways * distance);
    }
  }

  lookWalk(yaw, pitch) {
    this.walk.yaw = yaw;
    this.walk.pitch = T.MathUtils.clamp(pitch, -1.42, 1.42);
    this.updateCamera();
  }

  setPlacement(active) {
    this.placement = active;
    this.canvas.classList.toggle('placing', active);
  }

  controls() {
    const canvas = this.canvas;
    canvas.addEventListener('pointerdown', e => {
      if (e.button !== 0 || this.drag) return;
      const walking = this.view === 'walk';
      canvas.focus({ preventScroll: true });
      this.drag = {
        x: e.clientX, y: e.clientY, id: e.pointerId, walking,
        angle: walking ? this.walk.yaw : this.angle,
        elevation: walking ? this.walk.pitch : this.elevation,
      };
      canvas.setPointerCapture(e.pointerId);
    });
    canvas.addEventListener('pointermove', e => {
      if (!this.drag || this.drag.id !== e.pointerId) return;
      const dx = e.clientX - this.drag.x;
      const dy = e.clientY - this.drag.y;
      if (Math.abs(dx) + Math.abs(dy) > 5) this.drag.moved = true;
      if (!this.drag.moved) return;
      if (this.drag.walking) {
        this.lookWalk(this.drag.angle - dx * .005, this.drag.elevation - dy * .005);
      } else {
        this.angle = this.drag.angle - dx * .007;
        this.elevation = T.MathUtils.clamp(this.drag.elevation + dy * .0058, .25, 1.48);
        this.updateCamera();
      }
    });
    canvas.addEventListener('pointerup', e => {
      if (!this.drag || this.drag.id !== e.pointerId) return;
      const moved = this.drag.moved;
      this.drag = null;
      if (!moved) this.pick(e.clientX, e.clientY);
    });
    const endDrag = e => {
      if (this.drag?.id === e.pointerId) this.drag = null;
    };
    canvas.addEventListener('pointercancel', endDrag);
    canvas.addEventListener('lostpointercapture', endDrag);
    canvas.addEventListener('wheel', e => {
      if (this.view === 'walk') return;
      e.preventDefault();
      this.changeZoom(Math.exp(-e.deltaY * 0.0014), e.clientX, e.clientY);
    }, { passive: false });
    canvas.addEventListener('keydown', e => this.cameraKey(e));
    const clearInputs = () => {
      this.walkKeys.clear();
      this.walkPointers.clear();
      this.drag = null;
    };
    canvas.addEventListener('blur', () => this.walkKeys.clear());
    window.addEventListener('keyup', e => this.walkKeys.delete(e.code || e.key));
    window.addEventListener('blur', clearInputs);
    document.addEventListener('visibilitychange', () => {
      if (document.hidden) clearInputs();
    });

    this.viewport.querySelector('#crouch').addEventListener('click', () => this.crouch());
    for (const button of this.viewport.querySelectorAll('[data-walk-direction]')) {
      const direction = button.dataset.walkDirection;
      const step = () => {
        if (this.view !== 'walk') return;
        const forward = direction === 'forward' ? 1 : direction === 'back' ? -1 : 0;
        const sideways = direction === 'right' ? 1 : direction === 'left' ? -1 : 0;
        this.moveWalk(forward * .16, sideways * .16);
      };
      button.addEventListener('pointerdown', e => {
        if (e.button !== 0 || this.view !== 'walk') return;
        e.preventDefault();
        canvas.focus({ preventScroll: true });
        button.setPointerCapture(e.pointerId);
        this.walkPointers.set(e.pointerId, direction);
        step();
      });
      for (const type of ['pointerup', 'pointercancel', 'lostpointercapture']) {
        button.addEventListener(type, e => this.walkPointers.delete(e.pointerId));
      }
      button.addEventListener('click', e => {
        if (e.detail === 0) step();
      });
    }
  }

  cameraKey(e) {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === 'Enter') {
      e.preventDefault();
      const box = this.canvas.getBoundingClientRect();
      this.pick(box.x + box.width / 2, box.y + box.height / 2);
      return;
    }
    const key = e.code || e.key;
    if (this.view === 'walk') {
      if (key === 'KeyC') {
        e.preventDefault();
        if (!e.repeat) this.crouch();
        return;
      }
      if (!walkDirections[key]) return;
      e.preventDefault();
      if (e.shiftKey && key.startsWith('Arrow')) {
        this.walkKeys.delete(key);
        const yaw = key === 'ArrowLeft' ? .105 : key === 'ArrowRight' ? -.105 : 0;
        const pitch = key === 'ArrowUp' ? .085 : key === 'ArrowDown' ? -.085 : 0;
        this.lookWalk(this.walk.yaw + yaw, this.walk.pitch + pitch);
      } else {
        this.walkKeys.add(key);
      }
      return;
    }
    switch (e.key) {
      case 'ArrowLeft': this.angle += .15; break;
      case 'ArrowRight': this.angle -= .15; break;
      case 'ArrowUp': this.elevation = Math.min(1.48, this.elevation + .1); break;
      case 'ArrowDown': this.elevation = Math.max(.25, this.elevation - .1); break;
      case '+':
      case '=': this.changeZoom(1.14); e.preventDefault(); return;
      case '-': this.changeZoom(.88); e.preventDefault(); return;
      default: return;
    }
    e.preventDefault();
    this.updateCamera();
  }

  changeZoom(by, x, y) {
    const anchor = x === undefined ? null : this.pointerRay(x, y).ray.intersectPlane(this.groundPlane, new T.Vector3());
    this.zoom = Math.min(4.7 * this.scale, Math.max(.65, this.zoom * by));
    if (this.zoom <= 1) this.center.set(0, this.view === 'soil' ? .015 : -.105 * this.scale, 0);
    this.updateCamera();
    if (anchor && this.zoom > 1) {
      const target = this.pointerRay(x, y).ray.intersectPlane(this.groundPlane, new T.Vector3());
      if (target) {
        this.center.x = T.MathUtils.clamp(this.center.x + anchor.x - target.x, -this.half, this.half);
        this.center.z = T.MathUtils.clamp(this.center.z + anchor.z - target.z, -this.half, this.half);
        this.updateCamera();
      }
    }
  }

  pointerRay(x, y, box = this.canvas.getBoundingClientRect()) {
    this.pointer ??= new T.Vector2();
    this.pointer.set((x - box.left) / box.width * 2 - 1, -(y - box.top) / box.height * 2 + 1);
    this.ray.setFromCamera(this.pointer, this.camera);
    return this.ray;
  }

  pick(x, y) {
    const box = this.canvas.getBoundingClientRect();
    this.pointerRay(x, y, box);
    const pointer = this.pointer;
    const hit = this.ray.intersectObject(this.earthTop)[0];
    if (this.placement || this.view === 'soil') {
      if (hit) this.onPick({ x: hit.point.x, z: hit.point.z, soilIndex: this.soilCell(hit.point.x, hit.point.z) });
      return;
    }
    const wood = this.pickWood(hit?.distance ?? Infinity);
    if (wood !== null) {
      this.onPick({ woodId: wood });
      return;
    }
    const d = this.data;
    let nearest = null;
    let rose = null;
    let best = 24;
    for (let i = 0; i < d.length; i += STRIDE) {
      if (!d[i + 4]) continue;
      const h = d[i + 2];
      const flower = d[i + 3] && d[i + 4] === 3;
      const height = this.heightAt(d[i], d[i + 1]) + h * (flower ? 1 : .53);
      if (flower) this.vector.fromArray(this.flowerAnchors, i / STRIDE * 3);
      else this.vector.set(d[i], height, d[i + 1]);
      this.vector.project(this.camera);
      if (this.vector.z < -1 || this.vector.z > 1) continue;
      const dist = Math.hypot((this.vector.x - pointer.x) * box.width / 2, (this.vector.y - pointer.y) * box.height / 2);
      const score = dist - (flower ? 8 : 0) + this.vector.z * 3;
      if (score < best) { best = score; nearest = plantId(d, i); }
    }
    for (let i = 0; i < this.shrubs.length; i += SHRUB_STRIDE) {
      const r = this.shrubs;
      const part = r[i + 1];
      if (part === ROSE_PART.crown || part === ROSE_PART.root || part >= ROSE_PART.leafLitter) continue;
      const x = (r[i + 2] + r[i + 5]) / 2, z = (r[i + 4] + r[i + 7]) / 2;
      const base = (r[i + 3] + r[i + 6]) / 2;
      this.vector.set(x, this.heightAt(x, z) + base, z).project(this.camera);
      if (this.vector.z < -1 || this.vector.z > 1) continue;
      const distance = Math.hypot((this.vector.x - pointer.x) * box.width / 2, (this.vector.y - pointer.y) * box.height / 2);
      const score = distance - (part === ROSE_PART.flower ? 12 : 7) + this.vector.z * 3;
      if (score < best) { best = score; rose = r[i]; }
    }
    if (rose !== null) this.onPick({ shrubId: rose });
    else if (nearest !== null) this.onPick({ id: nearest });
  }

  pickWood(limit) {
    const data = this.shrubs;
    const start = new T.Vector3(), end = new T.Vector3(), contact = new T.Vector3();
    let nearest = null;
    let depth = limit;
    const now = performance.now() / 1000;
    for (let i = 0; i < data.length; i += SHRUB_STRIDE) {
      if (data[i + 1] !== ROSE_PART.woodLitter || data[i + 8] < .015
        || now - (this.debrisStarts.get(data[i + 13]) ?? -Infinity) < 1.25) continue;
      const radius = data[i + 8] * Math.sqrt(data[i + 10]) + .008;
      start.fromArray(data, i + 14);
      end.fromArray(data, i + 17);
      const gap = this.ray.ray.distanceSqToSegment(start, end, contact);
      if (gap > radius * radius) continue;
      const distance = contact.distanceTo(this.ray.ray.origin);
      if (distance > .02 && distance < depth) {
        depth = distance;
        nearest = data[i + 13];
      }
    }
    return nearest;
  }

  selectPlant(id) {
    this.shrubSelection = null;
    this.highlight = id;
    this.mark.visible = false;
    if (id === null || this.view === 'soil') return;
    for (let i = 0; i < this.data.length; i += STRIDE) {
      if (plantId(this.data, i) !== id) continue;
      const x = this.data[i], z = this.data[i + 1];
      this.mark.position.set(x, this.heightAt(x, z) + 0.015, z);
      this.mark.visible = true;
      break;
    }
  }

  selectShrub(id) {
    this.shrubSelection = id;
    this.highlight = null;
    this.mark.visible = false;
    if (id === null || this.view === 'soil') return;
    for (let i = 0; i < this.shrubs.length; i += SHRUB_STRIDE) {
      if (this.shrubs[i] !== id || this.shrubs[i + 1] !== ROSE_PART.crown) continue;
      const x = this.shrubs[i + 2], z = this.shrubs[i + 4];
      this.mark.position.set(x, this.heightAt(x, z) + .016, z);
      this.mark.visible = true;
      break;
    }
  }

  focusShrub(id, trunk = false) {
    let crown = null;
    let seedling = false;
    let height = 0;
    const d = this.shrubs;
    for (let i = 0; i < d.length; i += SHRUB_STRIDE) {
      if (d[i] !== id || d[i + 1] >= ROSE_PART.leafLitter) continue;
      if (d[i + 1] === ROSE_PART.crown) {
        crown = [d[i + 2], d[i + 4]];
        seedling = d[i + 8] !== 0;
      }
      height = Math.max(height, d[i + 3], d[i + 6]);
    }
    if (!crown) return;
    if (trunk) {
      this.elevation = .24;
      this.angle = Math.PI + .22;
    }
    this.center.set(crown[0], this.heightAt(...crown) + (trunk ? .62 : .48 * height), crown[1]);
    this.zoom = this.scale * (seedling ? 4.4 : trunk ? 2.32 : Math.min(1.68, 2.39 / Math.max(height, 1.0)));
    this.updateCamera();
  }

  resetRun(empty) {
    this.emptyRun = empty;
    this.walk = null;
    this.initialLitter.visible = !empty;
    this.debrisStarts.clear();
    this.fallingPieces = [];
    this.hasMovingDebris = false;
    for (const mesh of Object.values(this.fallingDebris)) mesh.count = 0;
    this.airborne = [];
    this.airborneIds.clear();
    this.snapshotTime = 0;
  }

  setData(plants, soil, shrubs, summary, ticked) {
    this.data = plants;
    this.soil = soil;
    this.shrubs = shrubs;
    const elapsed = summary[0] - (this.summary?.[0] ?? summary[0]);
    this.summary = summary;
    const t = performance.now() / 1000;
    if (ticked) this.snapshotTime = t;
    if (elapsed < 0 || elapsed > 1) {
      this.airborne = [];
      this.airborneIds.clear();
    }
    const rain = summary[1];
    const snowfall = summary[SNOWFALL];
    const precipitation = rain + snowfall;
    const sun = summary[2];
    const solarHeight = T.MathUtils.clamp((summary[32] - 8.2) / 7.6, 0, 1);
    const cloudCover = precipitation / (precipitation + 1.8);
    this.sun.intensity = 0.22 + sun * 3.86;
    this.sun.color.copy(lowSun).lerp(clearLight, solarHeight).lerp(cloudLight, cloudCover);
    this.ambient.intensity = T.MathUtils.lerp(1.44, 1.83, cloudCover);
    this.sun.position.set(-4.6 + solarHeight, 3.8 + solarHeight * 2.3, 3.35 - solarHeight * .7).multiplyScalar(this.scale);
    this.landscape.update(summary[32], summary[3], cloudCover, summary[MEAN_SNOW_DEPTH], this.sun.position);
    this.earthTop.material.color.setScalar(.93 - summary[12] * .3);
    this.rain.visible = this.view !== 'soil' && rain > 0.1;
    this.snowfall.visible = this.view !== 'soil' && snowfall > 0.1;
    this.snowCover.update(soil, this.grid, summary[MEAN_SNOW_DEPTH]);
    this.branchSnow.value = T.MathUtils.smoothstep(summary[MEAN_SNOW_DEPTH], .003, .072)
      * (1 - T.MathUtils.smoothstep(summary[3], -.7, 3.4)) * (1 - summary[4] * .4);
    if (this.view === 'walk') this.updateCamera();
    this.windy.userData.wind.value = summary[4];

    for (const mesh of this.plantMeshes) mesh.count = 0;
    for (const mesh of this.fieldMeshes) mesh.count = 0;
    const side = this.tileSide, cell = side / (2 * this.half);
    const tileIndex = x => Math.max(0, Math.min(side - 1, Math.floor((x + this.half) * cell)));
    if (this.flowerAnchors.length < plants.length / STRIDE * 3) {
      this.flowerAnchors = new Float32Array(plants.length / STRIDE * 3);
    }
    const newAir = new Set();
    const color = new T.Color();
    const tint = new T.Color();
    const greenStem = new T.Color('#94ab68');
    const ripeningStem = new T.Color('#c1ad6b');
    const greenHead = new T.Color('#8eaf57');
    const focus = this.detailCenter();
    const clumpWidth = this.grid > 100 ? Math.min(2.25, Math.sqrt((summary[6] + summary[7] + summary[8]) / 82000)) : 1;
    for (let a = 0; a < plants.length; a += STRIDE) {
      const x = plants[a], z = plants[a + 1];
      const h = plants[a + 2];
      const kind = plants[a + 3], stage = plants[a + 4];
      const health = plants[a + 6], id = plantId(plants, a);
      const look = hash(id);
      if (stage === 7) {
        newAir.add(id);
        if (newAir.size < 170 && !this.airborneIds.has(id)) {
          this.airborne.push({ x, z, start: t + look * .32, ground: this.heightAt(x, z), height: .24 + look * .38, direction: hash(id + 89) - .45 });
        }
        continue;
      }
      if (stage === 0 || h === 0) continue;
      const tile = this.fieldTiles[tileIndex(z) * side + tileIndex(x)].meshes;
      const green = plants[a + 17];
      const tuft = Math.sin(2.9 * x + 1.6 * z + 2.1 * Math.sin(z * 4.3)) * Math.cos(z * 3.7 - x * 4.6);
      const state = T.MathUtils.clamp((1 - green) * .89 + (1 - health) * .50, 0, .94);
      const pigment = plants[a + 11];
      const y = this.heightAt(x, z) - 0.004;
      const r = look * 6.283;
      color.copy(livingFoliage).multiplyScalar(.68 + hash(id + 102) * .54 + .22 * tuft);
      color.g *= .91 + pigment * .18 + .10 * tuft;
      color.r *= .85 + look * .32 - .18 * tuft;
      tint.copy(dryFoliage).multiplyScalar(.48 + look * .77 + .21 * tuft);
      color.lerp(tint, state);
      if (kind && (stage === 1 || stage === 6 || stage === 2 && h < .13)) {
        const radius = (.035 + Math.min(.070, h * .65)) * (.78 + look * .36);
        if (kind === 1) this.put(this.rosettes, color, pose(x, y + .004, z, radius, radius, radius, 0, r));
        else this.put(this.stems[1][0][id % 8], color.lerp(white, .46),
          pose(x, y, z, radius * 2.9, radius * .84, radius * 2.9, 0, r));
        if (stage !== 6 || plants[a + 14] < 256) continue;
      }
      if (kind === 0 || stage === 1) {
        const mesh = tile[id % 4];
        const distant = focus ? T.MathUtils.smoothstep((x - focus.x) ** 2 + (z - focus.z) ** 2, 12, 36) : 1;
        const s = h * (0.74 + look * .42) * (1 + distant * Math.max(0, clumpWidth - 1));
        const lodge = .12 * tuft + state * (.13 + .47 * hash(id + 51));
        this.put(mesh, color, pose(x, y, z, s, h * (.94 + .11 * tuft), s, lodge, r, (look - .5) * .31));
        if (kind === 0 && (stage === PLANT_HEADING || stage === 3 || stage === 4)) {
          const heading = stage === PLANT_HEADING ? plants[a + 14] : 1;
          const ripe = stage === 4 ? Math.min(1, .12 + plants[a + 14] / 10) : 0;
          const headSize = h * (1.14 + look * .38 + .14 * tuft);
          const stalkHeight = headSize * T.MathUtils.lerp(.55, .90, heading);
          const bend = (hash(id + 335) - .5) * .46 + .11 * tuft;
          const lean = (look - .5) * .35;
          color.copy(greenStem).lerp(ripeningStem, ripe).multiplyScalar(.86 + look * .21);
          const stalk = pose(x, y, z, headSize, stalkHeight, headSize, bend, r, lean);
          this.put(this.grassCulm, color, stalk);
          const tipX = x + stalk.elements[4], tipY = y + stalk.elements[5], tipZ = z + stalk.elements[6];
          const emerged = T.MathUtils.smoothstep(heading, .42, 1);
          const boot = T.MathUtils.smoothstep(heading, .06, .46) * (1 - emerged);
          if (boot > .02) {
            const width = headSize * (.30 + .68 * boot);
            this.put(this.grassSheath, color, pose(tipX, tipY, tipZ,
              width, headSize * (.48 + .52 * boot), width, bend, r, lean));
          }
          if (emerged > .005) {
            const spread = headSize * (.30 + .70 * emerged);
            color.copy(greenHead).lerp(white, .30 + .70 * ripe);
            this.put(tile[4], color, pose(tipX, tipY, tipZ,
              spread, headSize * emerged, spread, bend, r, lean));
          }
        }
        continue;
      }
      const dry = stage === 5 || stage === 6;
      const remains = dry ? plants[a + 14] : 0;
      const oldHeight = (remains >> 8) * .01;
      const wear = (remains & 255) / 255;
      // After seed release some heads shatter, some retain their empty cups.
      // Use stable per-plant break points so the silhouettes survive a time jump.
      const brittle = hash(id + 848);
      const broken = dry && (!oldHeight || wear > .26 + .66 * brittle);
      const m = this.stems[kind - 1][+dry][id % 8];
      const length = (oldHeight || h) * (broken ? .24 + .43 * hash(id + 218) : 1);
      const lateral = Math.max(.12, length) * (.79 + .42 * hash(id + 61));
      const tilt = dry ? .04 + .17 * look + wear * (.13 + .85 * hash(id + 717)) : .04 + .10 * look;
      if (dry) color.setRGB(1, .93, .82).multiplyScalar(.43 + .63 * hash(id + 86) + wear * .14);
      else color.setRGB(.82 + look * .17, .86 + health * .12, .72 + look * .19).lerp(tint, state * .69);
      const matrix = transform.compose(translation.set(x, y, z),
        orientation.setFromEuler(angles.set(0, r, -tilt, 'YXZ')), dimensions.set(lateral, length, lateral));
      this.put(m, color, matrix);
      const end = this.flowerTip.copy(m.geometry.userData.tip).applyMatrix4(matrix);
      const nod = Math.acos(m.geometry.userData.tangent.y) + tilt;
      if (stage === 3) {
        end.toArray(this.flowerAnchors, a / STRIDE * 3);
        const size = (kind === 1 ? .045 : .032) * (.73 + look * .54);
        if (kind === 1) color.setRGB(1.0, .95 + .05 * look, .87 + .13 * pigment);
        else color.copy(cloverHue).lerp(white, .72 + .19 * pigment)
          .offsetHSL((pigment - .5) * .10, 0, (pigment - .5) * .15);
        this.put(tile[4 + kind], color, pose(end.x, end.y, end.z, size, size, size,
          (look - .5) * .52, r, (hash(id + 43) - .5) * .57 - nod * .28));
      } else if (stage === 4 || dry && !broken) {
        const stripped = dry && wear > .07 + .43 * hash(id + 19);
        const size = (kind === 1 ? .018 : .022) * (.64 + look * .59);
        const droop = nod + (dry ? wear * 1.03 : .14);
        if (!dry) color.copy(white).lerp(tint, .24);
        this.put(this.spent[kind - 1][+stripped], color, transform.compose(translation.copy(end),
          orientation.setFromEuler(angles.set(.3 * (look - .5), r, -droop, 'YXZ')), dimensions.setScalar(size)));
      } else if (stage === 2 && plants[a + 14] >= 10) {
        const radius = (.005 + .005 * look) * T.MathUtils.smoothstep(plants[a + 14], 10, 17);
        if (radius > .0001) this.put(this.buds, color.set('#859a58'), pose(end.x, end.y, end.z,
          radius, radius * (kind === 1 ? .94 : 1.52), radius, 0, r, -nod));
      }
    }
    for (const mesh of this.plantMeshes) this.uploadInstances(mesh);
    for (const mesh of this.fieldMeshes) this.uploadInstances(mesh);
    this.airborneIds = newAir;
    this.drawShrubs(t, elapsed);
    if (this.shrubSelection !== null) this.selectShrub(this.shrubSelection);
    else this.selectPlant(this.highlight);
    if (this.view === 'soil') this.drawSoil();
    this.renderer.shadowMap.needsUpdate = true;
  }

  drawShrubs(time, elapsed) {
    const meshes = this.roseMeshes;
    const batches = [...Object.values(meshes), ...Object.values(this.groundDebris), ...Object.values(this.deadwoodLife)];
    for (const mesh of batches) mesh.count = 0;
    const drops = new Map();
    this.fallingPieces = [];
    const d = this.shrubs;
    this.walkTrunks = [];
    const bark = new T.Color('#756047');
    const youngWood = new T.Color('#6d743f');
    const deadWood = new T.Color('#93704b');
    const rootTip = new T.Color('#c8a377');
    const deepRoot = new T.Color('#71584a');
    const leafAutumn = new T.Color('#d9844d');
    const leafGreen = new T.Color('#d8e4bb');
    const pink = new T.Color('#e58baa');
    const bud = new T.Color('#a9a666');
    const hipGreen = new T.Color('#8a8e43');
    const hipRed = new T.Color('#ca422c');
    const plumBark = new T.Color('#817366');
    const yewBark = new T.Color('#6e5144');
    const yewGreen = new T.Color('#9dbf7d');
    const plumGreen = new T.Color('#e3eebd');
    const plumBrown = new T.Color('#e2974a');
    const petioleColor = new T.Color('#827541');
    const plumRaw = new T.Color('#8f9f4b');
    const joint = [], node = [];
    const focus = this.detailCenter();
    const plumRipe = new T.Color('#593759');
    const color = new T.Color();
    for (let i = 0; i < d.length; i += SHRUB_STRIDE) {
      const part = d[i + 1], species = d[i + 20];
      if (part === ROSE_PART.crown) continue;
      if (part === ROSE_PART.moss) {
        this.drawMoss(d, i, color);
        continue;
      }
      if (part >= ROSE_PART.leafLitter) {
        const id = d[i + 13];
        const newDrop = elapsed === 1 && d[i + 9] === 0;
        const start = this.debrisStarts.get(id) ?? (newDrop ? time : -Infinity);
        if (this.motion && elapsed >= 0 && elapsed <= 1 && time - start < 1.25) {
          drops.set(id, start);
          this.fallingPieces.push({ i, start });
        } else {
          this.drawDebris(this.groundDebris, i, 1);
        }
        continue;
      }
      let x = d[i + 2], y = d[i + 3], z = d[i + 4];
      const size = d[i + 8], age = d[i + 9], state = d[i + 10], angle = d[i + 11];
      const organ = d[i] * 397 + part * 1493 + d[i + 13] * 23;
      const variation = hash(organ);
      if (part === ROSE_PART.branch || part === ROSE_PART.root) {
        const root = part === ROSE_PART.root;
        const tip = [d[i + 5], d[i + 6], d[i + 7]];
        if (!root && y < .15 && tip[1] > .58 && size > .062) {
          const foot = (.27 - y) / (tip[1] - y);
          this.walkTrunks.push({
            x: T.MathUtils.lerp(x, tip[0], foot), z: T.MathUtils.lerp(z, tip[2], foot), radius: size + .18,
          });
        }
        const at = t => {
          const px = T.MathUtils.lerp(x, tip[0], t), pz = T.MathUtils.lerp(z, tip[2], t);
          const height = this.heightAt(px, pz);
          const py = T.MathUtils.lerp(y, tip[1], t) + angle * t * (1 - t);
          if (species === 4 && !root) {
            const bent = plumBend(px, py, pz, d[i], []);
            bent[1] += height;
            return bent;
          }
          return [px, root ? height + .010 + .008 * (-py) : height + py, pz];
        };
        if (root) color.copy(rootTip).lerp(deepRoot, T.MathUtils.clamp(-y * 1.32 + (1 - state) * .64, 0, .94));
        else if (species === 4) {
          const thick = size > .034;
          const mesh = thick ? meshes.trunk : meshes.shoot;
          if (thick) color.setScalar(.72 + .28 * state);
          else color.copy(deadWood).lerp(youngWood, state * Math.max(.08, 1 - age / 560))
            .lerp(plumBark, Math.min(.76, size * 20));
          const tipRadius = d[i + 14] || size * .38;
          const length = Math.hypot(tip[0] - x, tip[1] - y, tip[2] - z);
          const sections = Math.min(16, Math.max(1, Math.ceil(length / .21), Math.ceil(Math.abs(angle) * 17)));
          let start = at(0), baseRadius = size;
          for (let section = 1; section <= sections; section++) {
            const t = section / sections, end = at(t);
            const radius = T.MathUtils.lerp(size, tipRadius, t);
            const joined = section > 1 || d[i + 13] !== 0;
            this.put(mesh, color, axisPose(start, end, baseRadius, 1, joined ? baseRadius * .50 : 0));
            mesh.geometry.getAttribute('endRatio').setX(mesh.count - 1, radius / baseRadius);
            start = end;
            baseRadius = radius;
          }
          if (d[i + 15]) {
            const end = at(1), near = at(.88);
            if (state && y > .58 && length > .052 && age > 55) {
              const reach = (.066 + .156 * variation) * T.MathUtils.smoothstep(age, 55, 225);
              this.put(meshes.spur, white, pose(...end, reach, reach, reach,
                .8 * (hash(organ + 21) - .5), variation * 6.28, hash(organ + 88) - .45));
            }
            const radius = T.MathUtils.clamp(tipRadius * 1.25, .0019, .0044);
            color.set('#795342').lerp(bud, .15 + .30 * variation);
            this.put(meshes.winterBud, color, pose(...end, radius, radius * 1.55, radius,
              Math.atan2(end[2] - near[2], end[1] - near[1]), 0, -Math.atan2(end[0] - near[0], end[1] - near[1])));
          }
          continue;
        } else {
          const skin = species === 5 ? yewBark : bark;
          color.copy(deadWood).lerp(youngWood, T.MathUtils.clamp(state * (1.4 - 0.001 * age), 0, 1)).lerp(skin, species === 3 ? .54 : .72);
        }
        let start = at(0);
        const sections = species !== 3 && d[i + 12] > 1 ? 2 : 3;
        for (let segment = 1; segment <= sections; segment++) {
          const fraction = segment / sections;
          const end = at(fraction);
          this.put(root ? meshes.root : meshes.branch, color, axisPose(start, end, size * (1.14 - fraction * .61)));
          start = end;
        }
        continue;
      }
      let height = this.heightAt(x, z) + y;
      if (species === 3 || species === 5) {
        joint[0] = d[i + 5]; joint[2] = d[i + 7];
        joint[1] = d[i + 6] + this.heightAt(joint[0], joint[2]);
        if (Math.abs(x - joint[0]) + Math.abs(z - joint[2]) + Math.abs(height - joint[1]) > .001) {
          node[0] = x; node[1] = height; node[2] = z;
          this.put(meshes.petiole, petioleColor, axisPose(joint, node, species === 3 ? .00147 : .00074));
        }
      }
      if (species === 4) {
        plumBend(x, y, z, d[i], node);
        plumBend(d[i + 5], d[i + 6], d[i + 7], d[i], joint);
        joint[1] += this.heightAt(d[i + 5], d[i + 7]);
        node[1] += height - y;
        x = node[0]; height = node[1]; z = node[2];
        if (Math.abs(x - joint[0]) + Math.abs(z - joint[2]) + Math.abs(height - joint[1]) > .001) {
          this.put(meshes.petiole, petioleColor, axisPose(joint, node, part === ROSE_PART.leaf ? .00165 : .0021));
        }
      }
      if (part === ROSE_PART.leaf) {
        let mesh = species === 4 ? meshes.broadleaf : species === 5 ? meshes.needle : meshes.leaf;
        if (species === 4 && d[i + 12] > 0 && y > .49) {
          const distant = focus ? (x - focus.x) ** 2 + (z - focus.z) ** 2 > 96 : this.grid > 100;
          mesh = meshes['spray' + (distant ? 3 : organ % 3)];
        }
        const tint = species === 5 ? yewGreen : species === 4 ? plumGreen : leafGreen;
        color.copy(species === 4 ? plumBrown : leafAutumn).lerp(tint, state).multiplyScalar(.76 + variation * .45);
        if (species === 4) color.multiplyScalar(.65 + .45 * T.MathUtils.smoothstep(y, .5, 3.4));
        const lean = species === 5 ? .23 : .85;
        this.put(mesh, color, pose(x, height, z, size, size, size, (variation - .5) * lean * 1.5,
          -angle + Math.PI / 2, (hash(organ + 41) - .5) * .78));
      } else if (part === ROSE_PART.flower) {
        const spread = size * (.27 + state * .73);
        color.copy(bud).lerp(pink, .34 + .66 * state).lerp(white, .22 + .48 * d[i + 12]);
        if (species === 4) color.copy(white).lerp(bud, .12 * (1 - state));
        this.put(species === 4 ? meshes.blossom : meshes.flower, color, pose(x, height, z, spread, size, spread, (variation - .5) * 1.2, angle, hash(organ + 7) - .5));
      } else if (part === ROSE_PART.hip) {
        if (species === 4) color.copy(plumRaw).lerp(plumRipe, state).multiplyScalar(.84 + variation * .29);
        else color.copy(hipGreen).lerp(hipRed, state);
        this.put(species === 4 ? meshes.plum : meshes.hip, color, pose(x, height, z, size, size, size, (variation - .5) * .7, angle, (hash(organ + 13) - .5) * .8));
      }
    }
    this.debrisStarts = drops;
    this.drawFallingDebris(time);
    for (const mesh of batches) this.uploadInstances(mesh);
  }

  drawMoss(d, i, color) {
    const cover = d[i + 10];
    if (cover < .017) return;
    const [x, y, z] = plumBend(d[i + 2], d[i + 3], d[i + 4], d[i], []);
    const angle = d[i + 11], moisture = d[i + 12], radius = d[i + 8];
    const organic = d[i] * 1297 + d[i + 13] * 71;
    const base = this.heightAt(x, z) + y;
    const n = Math.ceil(cover * 31);
    const spread = .24 + radius * .51;
    for (let k = 0; k < n; k++) {
      const seed = organic + k * 7;
      const patch = angle + (hash(seed + 2) - .5) * .52;
      const px = x - Math.sin(angle) * radius + Math.sin(patch) * (radius + .005);
      const pz = z - Math.cos(angle) * radius + Math.cos(patch) * (radius + .005);
      const height = base + (hash(seed + 4) - .5) * spread + .034 * Math.sin(angle * 2 + d[i + 13]);
      const size = (.013 + .018 * hash(seed)) * (.63 + cover * .75);
      color.setRGB(.69 - .28 * moisture, .65 - .15 * moisture, .36 - .17 * moisture)
        .multiplyScalar(.73 + hash(seed + 5) * .34);
      this.put(this.roseMeshes.moss, color, pose(px, height, pz, size * 1.05, size * 1.20, size * .64, 0, patch, (hash(seed + 1) - .5) * .72));
    }
  }

  drawDebris(meshes, i, progress) {
    const d = this.shrubs;
    const leaf = d[i + 1] === ROSE_PART.leafLitter;
    const fruit = d[i + 1] === ROSE_PART.fruitLitter;
    const species = d[i + 20];
    const mass = d[i + 10];
    const angle = d[i + 11];
    const variation = hash(d[i + 13] + 271);
    const color = this.debrisColor;
    const size = d[i + 8] * Math.sqrt(mass);
    const point = (source, target, lift) => {
      const x = T.MathUtils.lerp(d[i + source], d[i + target], progress);
      const z = T.MathUtils.lerp(d[i + source + 2], d[i + target + 2], progress);
      const y = T.MathUtils.lerp(d[i + source + 1], lift, progress) + this.heightAt(x, z);
      return [x, y, z];
    };

    if (leaf) {
      const p = point(2, 14, .005);
      const flutter = (1 - progress) * Math.sin(progress * 34 + angle);
      const crumple = (1 - mass) * .45;
      const mesh = species === 4 ? meshes.broadleaf : species === 5 ? meshes.needle : meshes.leaf;
      if (species === 3) color.setScalar(.52 + mass * .41 + variation * .16);
      else color.set(species === 4 ? '#b37b43' : '#86754d').multiplyScalar(.53 + mass * .55 + variation * .19);
      this.put(mesh, color, pose(...p, size, size * (1 + crumple), size,
        flutter * .94 + crumple, angle + flutter * .62, flutter * 1.13 - crumple * .55));
      return;
    }

    if (fruit) {
      const p = point(2, 14, size * .92);
      color.set(angle > .89 ? '#a65974' : '#939857').multiplyScalar(.48 + mass * .52);
      this.put(meshes.fruit, color, pose(...p, size, size, size, .7 * progress, angle, progress));
      return;
    }

    const strength = d[i + WOOD_FIELDS.strength], bark = d[i + WOOD_FIELDS.bark];
    const isLog = d[i + 8] > .052;
    const stage = strength < .25 ? (isLog && strength > .14 ? 2 : 3)
      : strength < .62 && isLog ? 2 : bark < .74 ? 1 : 0;
    const radius = size * (1 + .20 * (1 - strength));
    const depth = size * (.37 + .63 * strength);
    const [a, b] = this.woodFallAxis(d, i, progress, depth);
    const tint = (species === 4 ? 1.01 : .91) * (.83 + .28 * variation)
      * (1.06 - .24 * d[i + WOOD_FIELDS.moisture]);
    color.setRGB(tint, tint * (species === 5 ? .88 : .99), tint * (species === 5 ? .8 : .96));
    this.put(meshes[`wood${stage}`], color, woodPose(a, b, radius, depth));
    if (progress === 1 && meshes === this.groundDebris) this.coverDeadwood(i, a, b, radius, depth, color);
  }

  coverDeadwood(i, a, b, radius, depth, color) {
    const d = this.shrubs;
    const initialRadius = d[i + 8];
    if (initialRadius < .009) return;
    const seed = d[i + 13] * 1031;
    const moss = d[i + WOOD_FIELDS.moss], moisture = d[i + WOOD_FIELDS.moisture];
    const brackets = d[i + WOOD_FIELDS.brackets], caps = d[i + WOOD_FIELDS.caps];
    if (moss < .08 && brackets < .18 && caps < .10) return;
    const length = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    const at = (along, angle, offset) => {
      const taper = 1 - .32 * along;
      const side = Math.cos(angle) * radius * taper;
      const crest = Math.sin(angle) * depth * taper;
      woodNormal.copy(woodCross).multiplyScalar(Math.cos(angle))
        .addScaledVector(woodUp, Math.sin(angle)).normalize();
      return [
        T.MathUtils.lerp(a[0], b[0], along) + woodCross.x * side + woodUp.x * crest + woodNormal.x * offset,
        T.MathUtils.lerp(a[1], b[1], along) + woodCross.y * side + woodUp.y * crest + woodNormal.y * offset,
        T.MathUtils.lerp(a[2], b[2], along) + woodCross.z * side + woodUp.z * crest + woodNormal.z * offset,
      ];
    };

    if (moss >= .08) {
      const tufts = Math.min(130, Math.round(moss * length * (16 + initialRadius * 190)));
      for (let n = 0; n < tufts; n++) {
        const h = seed + 19 * n;
        const along = .045 + .91 * hash(h + 130);
        const angle = .12 + 2.90 * hash(h + 31);
        const p = at(along, angle, .002);
        const spread = Math.min(.078, .014 + initialRadius * .40) * (.65 + .69 * hash(h + 5));
        color.setRGB(.54 - moisture * .20, .72 - moisture * .18, .30 - moisture * .13)
          .multiplyScalar(.70 + .58 * hash(h + 85));
        transform.compose(translation.set(...p), orientation.setFromUnitVectors(outwards, woodNormal),
          dimensions.set(spread * 1.3, spread, spread * .62));
        this.put(this.deadwoodLife.moss, color, transform);
      }
    }

    if (brackets >= .18 && initialRadius > .017 && hash(seed + 740) < .70) {
      const stack = Math.min(9, Math.ceil(brackets * Math.max(2.8, length * 7.5)));
      const side = hash(seed + 81) > .5 ? .09 : Math.PI - .09;
      const colony = .19 + .59 * hash(seed + 127);
      for (let n = 0; n < stack; n++) {
        const h = seed + 357 + 39 * n;
        const along = T.MathUtils.clamp(colony + (hash(h + 119) - .5) * .77, .05, .96);
        const p = at(along, side + (hash(h) - .5) * .65, -.003);
        const size = (.020 + initialRadius * .67) * (.52 + brackets * .58) * (.52 + .72 * hash(h + 7));
        color.setScalar(.78 + .42 * hash(h + 3));
        this.put(this.deadwoodLife.brackets, color, pose(...p, size, size, size,
          .12 * (hash(h + 5) - .5), Math.atan2(woodNormal.x, woodNormal.z)));
      }
    }

    if (caps >= .10 && initialRadius > .017 && hash(seed + 531) < .74) {
      const count = Math.min(9, 1 + Math.floor(caps * 17));
      const group = .14 + .72 * hash(seed + 60);
      for (let n = 0; n < count; n++) {
        const h = seed + 637 + 53 * n;
        const along = T.MathUtils.clamp(group + (hash(h + 91) - .5) * .33, .034, .967);
        const p = at(along, .53 + 2.13 * hash(h + 33), -.002);
        const size = (.031 + initialRadius * .23) * (.66 + caps * .90) * (.58 + .82 * hash(h + 29));
        color.setScalar(.76 + .45 * hash(h + 17));
        this.put(this.deadwoodLife.caps, color, pose(...p, size, size * 1.23, size,
          (hash(h + 16) - .5) * .54, hash(h + 3) * 6.283, (hash(h + 13) - .5) * .45));
      }
    }
  }

  woodFallAxis(data, i, progress, radius) {
    const settledBase = [data[i + 14], data[i + 15], data[i + 16]];
    const settledTip = [data[i + 17], data[i + 18], data[i + 19]];
    if (progress === 1) return [settledBase, settledTip];

    const start = offset => {
      const x = data[i + offset], z = data[i + offset + 2];
      return new T.Vector3(x, data[i + offset + 1] + this.heightAt(x, z), z);
    };
    const yaw = data[i + 11], pitch = data[i + 12];
    const hinge = new T.Vector3(Math.sin(yaw), 0, -Math.cos(yaw));
    // Interpolate each point along the shared arc about the fracture. This
    // keeps bud-scar joints together as a multi-year trunk rotates to ground.
    const arc = (origin, target) => {
      const chord = new T.Vector3(...target).sub(origin);
      if (Math.abs(pitch) < .001) return origin.addScaledVector(chord, progress);
      const along = hinge.dot(chord);
      chord.addScaledVector(hinge, -along).applyAxisAngle(hinge, (progress - 1) * pitch / 2);
      const fraction = Math.sin(progress * pitch / 2) / Math.sin(pitch / 2);
      return origin.addScaledVector(chord, fraction).addScaledVector(hinge, along * progress);
    };
    const base = arc(start(2), settledBase), end = arc(start(5), settledTip);
    const direction = end.clone().sub(base).normalize();

    // While the axis rotates, keep the lower end above the terrain. At rest
    // both endpoints come from the simulation's terrain and wood contacts.
    const clearance = radius * Math.sqrt(Math.max(0, 1 - direction.y ** 2));
    const lift = Math.max(0, this.heightAt(base.x, base.z) + clearance - base.y,
      this.heightAt(end.x, end.z) + clearance * .68 - end.y);
    base.y += lift;
    end.y += lift;
    return [base.toArray(), end.toArray()];
  }

  drawFallingDebris(time) {
    this.hasMovingDebris = false;
    for (const mesh of Object.values(this.fallingDebris)) mesh.count = 0;
    for (const { i, start } of this.fallingPieces) {
      const leaf = this.shrubs[i + 1] === ROSE_PART.leafLitter;
      const wood = this.shrubs[i + 1] === ROSE_PART.woodLitter;
      const duration = leaf ? .73 + .51 * hash(this.shrubs[i + 13])
        : wood ? .96 : .66;
      const progress = T.MathUtils.clamp((time - start) / duration, 0, 1);
      this.drawDebris(this.fallingDebris, i, progress ** (leaf ? 1.25 : 1.85));
      this.hasMovingDebris ||= progress < 1;
    }
    for (const mesh of Object.values(this.fallingDebris)) this.uploadInstances(mesh);
  }

  put(mesh, color, matrix) {
    const i = mesh.count;
    if (i >= mesh.instanceMatrix.count) {
      if (!mesh.userData.growInstances) return;
      mesh.dispose();
      mesh.instanceMatrix = growInstanceBuffer(mesh.instanceMatrix);
      const taper = mesh.geometry.getAttribute('endRatio');
      if (taper) mesh.geometry.setAttribute('endRatio', growInstanceBuffer(taper));
      if (mesh.instanceColor) mesh.instanceColor = growInstanceBuffer(mesh.instanceColor);
    }
    mesh.setMatrixAt(i, matrix);
    if (color) mesh.setColorAt(i, color);
    mesh.count++;
  }

  uploadInstances(mesh) {
    if (!mesh.count) return;
    for (const buffer of [mesh.instanceMatrix, mesh.instanceColor, mesh.geometry.getAttribute('endRatio')]) {
      if (!buffer) continue;
      buffer.clearUpdateRanges();
      buffer.addUpdateRange(0, mesh.count * buffer.itemSize);
      buffer.needsUpdate = true;
    }
  }

  drawSoil() {
    const earth = this.soilTop.geometry;
    const pos = earth.getAttribute('position');
    const color = earth.getAttribute('color');
    const dry = new T.Color('#b78750');
    const damp = new T.Color('#78845d');
    const wet = new T.Color('#497d8a');
    const c = new T.Color();
    const grid = this.grid;
    const clampTile = i => Math.min(grid - 1, Math.max(0, i));
    const at = (i, k) => this.soil[(clampTile(i) + clampTile(k) * grid) * SOIL_STRIDE];
    for (let j = 0; j < pos.count; j++) {
      const x = pos.getX(j) * this.scale, z = pos.getZ(j) * this.scale;
      const wx = (x + this.half) / .12 - .5;
      const wz = (z + this.half) / .12 - .5;
      const i = Math.floor(wx), k = Math.floor(wz);
      const w = T.MathUtils.lerp(T.MathUtils.lerp(at(i, k), at(i + 1, k), wx - i),
        T.MathUtils.lerp(at(i, k + 1), at(i + 1, k + 1), wx - i), wz - k);
      const grain = .86 + .12 * hash(j + 129) + .10 * Math.sin(x * 18.9 + z * 11);
      if (w < .5) c.copy(dry).lerp(damp, Math.max(0, (w - .09) / .41));
      else c.copy(damp).lerp(wet, (w - .5) * 2);
      c.multiplyScalar(grain);
      color.setXYZ(j, c.r, c.g, c.b);
    }
    color.needsUpdate = true;

    const lines = [];
    const stems = new Map();
    const d = this.data;
    for (let a = 0; a < d.length; a += STRIDE) {
      if (d[a + 4] > 0 && d[a + 4] < 5) stems.set(plantId(d, a), a);
    }
    for (const [id, a] of stems) {
      const parent = plantOrigin(d, a) === 1 ? stems.get(plantParent(d, a)) : undefined;
      const look = hash(id * 5);
      if (look > .19 && parent === undefined) continue;
      const x = d[a], z = d[a + 1];
      if (parent !== undefined) {
        lines.push(x, this.heightAt(x, z) + .01, z, d[parent], this.heightAt(d[parent], d[parent + 1]) + .01, d[parent + 1]);
      }
      const count = d[a + 3] === 0 ? 3 : 5;
      for (let j = 0; j < count; j++) {
        let px = x, pz = z;
        const r = hash(id + j * 53) * 6.283;
        const step = (.009 + .025 * hash(id * 11 + j));
        for (let k = 0; k < 3; k++) {
          const rx = px + step * Math.cos(r + k * .38);
          const rz = pz + step * Math.sin(r + k * .38);
          if (Math.abs(rx) > this.half - .015 || Math.abs(rz) > this.half - .015) break;
          lines.push(px, this.heightAt(px, pz) + .011, pz, rx, this.heightAt(rx, rz) + .011, rz);
          px = rx; pz = rz;
        }
      }
    }
    this.roots.geometry.dispose();
    this.roots.geometry = new T.BufferGeometry();
    this.roots.geometry.setAttribute('position', new T.Float32BufferAttribute(lines, 3));
    this.worms.count = 0;
    for (let i = 0; i < grid * grid; i++) {
      const abundance = this.soil[i * SOIL_STRIDE + 4];
      if (hash(i + 1569) > abundance * .42 * Math.min(1, 25000 / (grid * grid))) continue;
      const x = (i % grid + .5) * .12 - this.half;
      const z = (Math.floor(i / grid) + .5) * .12 - this.half;
      const s = .66 + hash(i * 9) * .35;
      this.put(this.worms, null, pose(x, this.heightAt(x, z) + .014, z, s, s, s, 0, hash(i) * 6.283));
    }
    this.uploadInstances(this.worms);
  }

  animateWeather(t) {
    const s = this.summary;
    if (!s) return;
    const dt = t - this.snapshotTime;
    if (this.snowfall.visible) {
      this.snowfall.update(t, s[SNOWFALL], s[4], this.scale, this.view === 'walk', this.renderer.getPixelRatio());
    }
    if (this.rain.visible) {
      const n = Math.min(MAX_RAIN_DROPS, Math.ceil(Math.max(20, s[1] * 23) * this.scale ** 2));
      const height = this.view === 'walk' ? 3.1 : 1.54;
      const rainSpread = Math.max(2, height);
      this.rain.geometry.setDrawRange(0, n * 2);
      for (let i = 0; i < n; i++) {
        const a = i * 3;
        const x = (this.rainOffsets[a] - .5) * 3.7 * this.scale;
        const z = (this.rainOffsets[a + 1] - .5) * 3.3 * this.scale;
        const y = height - ((t * (1.1 + s[4] * .8) + this.rainOffsets[a + 2] * rainSpread) % (height + .06));
        const o = i * 6;
        this.rainPoints[o] = x + y * .22;
        this.rainPoints[o + 1] = y;
        this.rainPoints[o + 2] = z;
        this.rainPoints[o + 3] = x + y * .22 - .021;
        this.rainPoints[o + 4] = y - .086;
        this.rainPoints[o + 5] = z + .006;
      }
      this.rain.geometry.getAttribute('position').needsUpdate = true;
    }

    const bee = this.visitor.bee;
    bee.visible = this.view !== 'soil' && s[5] > 0 && dt < 1.42;
    if (bee.visible) {
      const r = Math.max(.05, Math.abs(dt - .60) ** 1.38 * 1.95);
      bee.position.set(s[25] + Math.sin(dt * 6.0) * r, s[33] + .09 + r * .31 + Math.sin(dt * 9) * .048, s[26] + Math.cos(dt * 6.0) * r);
      bee.rotation.set(.12 * Math.sin(dt * 12), -dt * 6, .24 * Math.sin(dt * 9));
      for (let k = 0; k < 2; k++) this.visitor.wings[k].rotation.z = (k ? -1 : 1) * Math.sin(dt * 90) * .83;
    }
    const bird = this.bird.bird;
    bird.visible = this.view !== 'soil' && Math.abs(s[27]) < this.half && dt < 1.62;
    if (bird.visible) {
      const x = (dt / 1.62 - .5) * 3.6 * this.scale;
      bird.position.set(s[27] + x, .12 + Math.abs(x) * .53, s[28] + x * .43);
      bird.rotation.set(0, 1.17, Math.cos(dt * 7) * .13);
      for (let k = 0; k < 2; k++) this.bird.wings[k].rotation.z = (k ? -1 : 1) * Math.sin(dt * 39) * .65;
    }
  }

  frame(ms) {
    requestAnimationFrame(t => this.frame(t));
    const walking = this.view === 'walk';
    if (document.hidden || this.fastForward || ms - this.lastFrame < (walking ? 14 : 19)) return;
    const seconds = Math.min(.05, (ms - this.lastFrame) / 1000);
    this.lastFrame = ms;
    if (walking) this.advanceWalk(seconds);
    const now = ms / 1000;
    this.windy.userData.time.value = this.motion ? now : 0;
    this.animateWeather(this.motion ? now : this.snapshotTime + .5);
    this.air.count = 0;
    this.airborne = this.airborne.filter(item => now - item.start < 1.49);
    for (const { x, z, start, ground, height, direction } of this.airborne) {
      if (now < start) continue;
      const f = Math.min(1, (now - start) / 1.05);
      const y = ground + .008 + height * (1 - f * f);
      const drift = (1 - f) * direction * .23;
      this.put(this.air, null, pose(x + drift, y, z + drift * .4, .006, .009, .005, f * 13, f * 6, 0));
    }
    this.uploadInstances(this.air);
    if (this.hasMovingDebris && this.view !== 'soil') {
      this.drawFallingDebris(now);
      this.renderer.shadowMap.needsUpdate = true;
    }
    if (walking && this.canUseLens) {
      this.lens ??= new WalkLens();
      this.lens.render(this.renderer, this.scene, this.camera, this.walk.low);
    } else {
      this.renderer.render(this.scene, this.camera);
    }
  }
}
