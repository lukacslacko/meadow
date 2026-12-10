import * as T from './vendor/three.module.min.js';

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

export function plumTrunk(random) {
  const canvas = document.createElement('canvas');
  canvas.width = 256;
  canvas.height = 512;
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = '#75645a';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  for (let i = 0; i < 1900; i++) {
    const x = random() * 256, y = random() * 512;
    ctx.fillStyle = i % 3 ? `rgba(38,28,22,${.05 + .19 * random()})` : `rgba(225,185,147,${.06 + .19 * random()})`;
    ctx.fillRect(x, y, 1 + random() * 3.5, 3 + random() ** 2 * 114);
  }
  // The small crosswise markings remain visible near the trunk.
  for (let i = 0; i < 480; i++) {
    const x = random() * 256, y = random() * 512, length = 2 + random() ** 2 * 26;
    ctx.fillStyle = 'rgba(35,23,17,0.34)';
    ctx.fillRect(x, y, length, 0.6 + random() * 1.5);
    ctx.fillStyle = 'rgba(219,179,139,0.20)';
    ctx.fillRect(x + 1, y + 1.5, length * .75, 1);
  }
  const map = new T.CanvasTexture(canvas);
  map.colorSpace = T.SRGBColorSpace;
  map.wrapS = T.RepeatWrapping;
  return new T.MeshStandardMaterial({ map, bumpMap: map, bumpScale: .018, roughness: .94 });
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
        transformed.xz *= mix(1.0, endRatio, position.y + 0.5);`);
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
