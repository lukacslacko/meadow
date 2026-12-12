import * as T from './vendor/three.module.min.js';
import { Sprig } from './field-model.js?v=18';

export function simpleLeaf(needle = false) {
  const positions = [], colors = [], indices = [];
  const steps = needle ? 3 : 7;
  const ribs = new T.Color(needle ? '#a6ba70' : '#a5b961');
  const edge = new T.Color(needle ? '#395941' : '#577639');
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const profile = needle ? Math.sin(Math.PI * t) ** .43 : Math.sin(Math.PI * t) ** .8;
    for (let side = -1; side <= 1; side++) {
      const width = needle ? .109 : .34 * (i % 2 ? 1 : .84);
      positions.push(width * profile * side, .18 * t * t + profile * (side ? -.022 : .046), t);
      const tint = edge.clone().lerp(ribs, side ? .12 + t * .2 : .53 + t * .23);
      colors.push(tint.r, tint.g, tint.b);
    }
    if (i === steps) continue;
    for (let j = 0; j < 2; j++) {
      const a = i * 3 + j;
      indices.push(a, a + 3, a + 1, a + 1, a + 3, a + 4);
    }
  }
  const geometry = new T.BufferGeometry();
  geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('color', new T.Float32BufferAttribute(colors, 3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  return geometry;
}

export function yewSpray() {
  const mesh = new Sprig();
  const a = new T.Vector3(), b = new T.Vector3(0, .19, 1.13);
  mesh.stem([a, b], .025, .010, new T.Color('#778245'), 3);
  for (let i = 0; i < 9; i++) {
    const side = i % 2 ? 1 : -1;
    const color = new T.Color('#3e632e').lerp(new T.Color('#98b951'), .068 * i);
    const base = b.clone().multiplyScalar(i / 10);
    mesh.leaf(base, 1.57 + side * (1.2 - .053 * i), .53 + Math.sin(i) * .09,
      .10 + .1 * Math.cos(i * 2.4), .044, .061, side * .36, color, 2);
  }
  return mesh.geometry();
}

export function plumBlossom(roseGeometry) {
  const geometry = roseGeometry.clone();
  const colors = geometry.getAttribute('color');
  const position = geometry.getAttribute('position');
  for (let i = 0; i < colors.count; i++) {
    const radius = Math.hypot(position.getX(i), position.getZ(i));
    if (radius > .225) {
      const margin = .9 + .1 * Math.min(1, radius);
      colors.setXYZ(i, margin, margin * .98, margin * .94);
    }
  }
  return geometry;
}

export function plumFruit() {
  const geo = new T.SphereGeometry(1, 12, 9);
  const positions = geo.getAttribute('position');
  for (let i = 0; i < positions.count; i++) {
    const x = positions.getX(i), y = positions.getY(i), z = positions.getZ(i);
    const seam = 1 - .12 * Math.exp(-x * x * 140) * Math.max(0, z);
    positions.setXYZ(i, x * (.90 - .09 * y), y * 1.22 - .30, z * seam * (.94 - .08 * y));
  }
  geo.computeVertexNormals();
  return geo;
}

// A leaf snapshot controls a short fruiting spur. Small seedlings and
// fallen leaves use the individual blade instead of the full spray.
export function plumSpray(random, compact = false) {
  const mesh = new Sprig();
  const bark = new T.Color('#867747');
  const petiole = new T.Color('#9e9f54');
  const path = [new T.Vector3()];
  const turn = random() - .5;
  const count = compact ? 3 : 6;
  for (let j = 0; j < count; j++) {
    const t = (j + 1) / count;
    const base = new T.Vector3(.19 * Math.sin(t * 5), .46 * t + .24 * t * t, t * 1.24);
    path.push(base);
    const yaw = Math.PI / 2 + (j === count - 1 ? .2 : (j % 2 ? 1 : -1) * (.73 + random() * 1.09)) + turn;
    const joint = base.clone().add(new T.Vector3(.16 * Math.cos(yaw), .08, .16 * Math.sin(yaw)));
    mesh.stem([base, joint], .014, .007, petiole, 3);
    const len = .71 + random() * .51;
    const green = new T.Color('#426832').lerp(new T.Color('#a5b94a'), .12 + .42 * t + .28 * random());
    mesh.leaf(joint, yaw, len, -.61 + .85 * random() + .24 * t,
      len * (.22 + random() * .09), .12 + random() * .18, random() * 1.35 - .68,
      green, compact ? 5 : 9, .14);
  }
  mesh.stem(path, .026, .009, bark);
  return mesh.geometry();
}

// Fine, dormant laterals at actual terminal buds, retained after leaf fall.
export function plumSpur(random) {
  const mesh = new Sprig();
  const wood = new T.Color('#85573a');
  const bud = new T.Color('#a45738');
  for (let j = 0; j < 3; j++) {
    const a = j * 2.4 + random(), reach = .33 + .47 * random();
    const path = [new T.Vector3()];
    for (let i = 1; i <= 4; i++) {
      const p = path[i - 1].clone().add(new T.Vector3(
        Math.cos(a) * reach * .25 + .12 * (random() - .5),
        .04 + random() * .16,
        Math.sin(a) * reach * .25 + .12 * (random() - .5)));
      path.push(p);
      if (i > 1) {
        const tip = p.clone().add(new T.Vector3(.051 * Math.cos(a + i), .046, .051 * Math.sin(a + i)));
        mesh.stem([p, tip], .021, .004, bud, 4);
      }
    }
    mesh.stem(path, .018, .006, wood);
  }
  return mesh.geometry();
}

// Shift whole junctions in a continuous field. A twig, its parent and its
// petiole therefore sample the same bend at their common point.
export function plumBend(x, y, z, seed, point) {
  const w = Math.min(Math.max(0, y) * .045, .053);
  const phase = 1.9 * x - 2.1 * z + seed;
  point[0] = x + w * (Math.sin(phase + 3.6 * y) + .24 * Math.sin(7.4 * z + 8.7 * y));
  point[1] = y + w * .62 * Math.sin(5.1 * x + 3.6 * z - seed);
  point[2] = z + w * (.95 * Math.cos(2.2 * y - phase) + .35 * Math.sin(7.8 * x + 5.1 * y));
  return point;
}

export function plumTrunk() {
  const map = new T.TextureLoader().load(new URL('plum-bark.webp', import.meta.url).href);
  map.colorSpace = T.SRGBColorSpace;
  map.wrapS = T.RepeatWrapping;
  map.wrapT = T.MirroredRepeatWrapping;
  map.anisotropy = 6;
  return new T.MeshStandardMaterial({ map, bumpMap: map, bumpScale: .006, roughness: .90 });
}

// Scale the upper ring of each instance to the radius of its simulated continuation.
// The depth pass uses the same silhouette as the visible wood.
export function taperedWood(mesh) {
  const taper = new T.InstancedBufferAttribute(new Float32Array(mesh.instanceMatrix.count), 1);
  mesh.geometry.setAttribute('endRatio', taper.setUsage(T.DynamicDrawUsage));
  const apply = shader => {
    shader.vertexShader = 'attribute float endRatio;\n' + shader.vertexShader
      .replace('#include <beginnormal_vertex>', `#include <beginnormal_vertex>
        if (abs(objectNormal.y) < .5) objectNormal.y += 1.0 - endRatio;`)
      .replace('#include <begin_vertex>', `#include <begin_vertex>
        float woodT = position.y + .5;
        float theta = atan(position.z, position.x + .00001);
        float radius = length(instanceMatrix[0].xyz);
        float ring = sin(5. * theta + 1.7 * woodT) + .6 * sin(9. * theta - 2.1 * woodT);
        float flute = (1. + .046 * ring * smoothstep(.006,.06,radius));
        float flare = 1. + smoothstep(.064,.12,radius) * (.16 + .066 * ring) * pow(1. - woodT, 5.);
        transformed.xz *= mix(1.0, endRatio, woodT) * flute * flare;`)
      .replace('#include <uv_vertex>', `#include <uv_vertex>
        #ifdef USE_MAP
          vec2 woodUV = vec2(max(1.,floor(.5 + length(instanceMatrix[0].xyz) * 13.)),
            length(instanceMatrix[1].xyz) * 2.1);
          vMapUv = uv * woodUV + vec2(0., instanceMatrix[3].y * 1.57);
          #ifdef USE_BUMPMAP
            vBumpMapUv = vMapUv;
          #endif
        #endif`);
  };
  mesh.material.onBeforeCompile = apply;
  mesh.material.customProgramCacheKey = () => 'meadow-wood-taper';
  mesh.customDepthMaterial = new T.MeshDepthMaterial({ depthPacking: T.RGBADepthPacking });
  mesh.customDepthMaterial.onBeforeCompile = apply;
  mesh.customDepthMaterial.customProgramCacheKey = () => 'meadow-wood-taper-depth';
  return mesh;
}

export function mossTuft(random) {
  const positions = [], colors = [];
  const base = new T.Color('#405331'), tip = new T.Color('#a3b361');
  for (let i = 0; i < 36; i++) {
    const turn = random() * Math.PI * 2, distance = .75 * Math.sqrt(random());
    const x = Math.cos(turn) * distance, y = Math.sin(turn) * distance;
    const h = (.12 + random() * .53) * (1.02 - distance * .56);
    const width = .075 + random() * .12;
    positions.push(x - width, y, 0, x + width, y, 0, x, y + .14 + random() * .33, h);
    positions.push(x, y - width, 0, x, y + width, 0, x + (random() - .5) * .43, y + .16, h);
    const green = base.clone().lerp(tip, .43 + random() * .53);
    for (let face = 0; face < 2; face++) colors.push(base.r, base.g, base.b, green.r, green.g, green.b, green.r, green.g, green.b);
  }
  const geo = new T.BufferGeometry();
  geo.setAttribute('position', new T.Float32BufferAttribute(positions, 3));
  geo.setAttribute('color', new T.Float32BufferAttribute(colors, 3));
  geo.computeVertexNormals();
  return geo;
}
