import * as T from './vendor/three.module.min.js';

function mesh(parts) {
  const positions = [];
  const colors = [];
  const point = new T.Vector3();
  for (const { geometry, color, matrix } of parts) {
    const indexed = geometry.index;
    const position = geometry.getAttribute('position');
    const tint = geometry.getAttribute('color');
    const count = indexed?.count ?? position.count;
    for (let i = 0; i < count; i++) {
      const index = indexed ? indexed.getX(i) : i;
      point.fromBufferAttribute(position, index);
      if (matrix) point.applyMatrix4(matrix);
      positions.push(point.x, point.y, point.z);
      if (tint) colors.push(tint.getX(index), tint.getY(index), tint.getZ(index));
      else colors.push(color.r, color.g, color.b);
    }
  }
  const result = new T.BufferGeometry();
  result.setAttribute('position', new T.Float32BufferAttribute(positions, 3));
  result.setAttribute('color', new T.Float32BufferAttribute(colors, 3));
  result.computeVertexNormals();
  return result;
}

function leaflet(length, width, x, z, yaw, dry) {
  const positions = [];
  const colors = [];
  const indices = [];
  const steps = dry ? 6 : 14;
  const midrib = new T.Color(dry ? '#e4b277' : '#7e9a56');
  const edge = new T.Color(dry ? '#b76d3b' : '#356237');
  const cos = Math.cos(yaw), sin = Math.sin(yaw);
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const serration = i % 2 ? 0.78 : 1.08;
    const span = width * Math.sin(Math.PI * t) ** 0.72 * serration;
    const pigment = edge.clone().lerp(midrib, 0.18 + Math.sin(Math.PI * t) * 0.24);
    for (let j = -1; j <= 1; j++) {
      const side = span * j;
      const forward = t * length;
      positions.push(x + side * cos + forward * sin, Math.sin(Math.PI * t) * (j ? 0.026 : 0.068), z - side * sin + forward * cos);
      const color = j ? pigment : pigment.clone().lerp(midrib, 0.36);
      colors.push(color.r, color.g, color.b);
    }
    if (i < steps) for (let j = 0; j < 2; j++) {
      const a = i * 3 + j;
      indices.push(a, a + 3, a + 1, a + 1, a + 3, a + 4);
    }
  }
  const geometry = new T.BufferGeometry();
  geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('color', new T.Float32BufferAttribute(colors, 3));
  geometry.setIndex(indices);
  return geometry;
}

export function roseLeaf(dry = false) {
  const twig = new T.CylinderGeometry(0.012, 0.016, 0.86, 5);
  twig.rotateX(Math.PI / 2);
  twig.translate(0, 0.014, 0.27);
  const parts = [{ geometry: twig, color: new T.Color(dry ? '#a5794d' : '#88a45d') }];
  for (const side of [-1, 1]) {
    parts.push({ geometry: leaflet(0.45, 0.14, 0, 0.045, side * 1.04, dry) });
    parts.push({ geometry: leaflet(0.48, 0.17, 0, 0.30, side * 0.83, dry) });
  }
  parts.push({ geometry: leaflet(0.57, 0.17, 0, 0.55, 0.04, dry) });
  return mesh(parts);
}

function petal(angle, curl) {
  const positions = [];
  const colors = [];
  const indices = [];
  const base = new T.Color('#fff3e6');
  const tip = new T.Color('#e68ca7');
  const cos = Math.cos(angle), sin = Math.sin(angle);
  for (let i = 0; i <= 8; i++) {
    const t = i / 8;
    const radial = 0.13 + t * (0.82 + curl * 0.08);
    const span = (0.08 + 0.42 * Math.sin(Math.PI * t * 0.86) ** 0.78) * (i === 8 ? 0.82 : 1);
    for (let j = -2; j <= 2; j++) {
      const edge = j / 2;
      const sideways = span * edge;
      const y = 0.035 + t * t * (0.21 + curl * 0.11) + (1 - Math.abs(edge)) * t * 0.076;
      positions.push(cos * radial - sin * sideways, y, sin * radial + cos * sideways);
      const color = base.clone().lerp(tip, t * 0.87 + 0.10 * Math.abs(edge));
      colors.push(color.r, color.g, color.b);
    }
    if (i < 8) for (let j = 0; j < 4; j++) {
      const a = i * 5 + j;
      indices.push(a, a + 1, a + 5, a + 1, a + 6, a + 5);
    }
  }
  const geometry = new T.BufferGeometry();
  geometry.setAttribute('position', new T.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('color', new T.Float32BufferAttribute(colors, 3));
  geometry.setIndex(indices);
  return geometry;
}

export function roseFlower() {
  const parts = Array.from({ length: 5 }, (_, i) => ({ geometry: petal(i * Math.PI * 2 / 5, (i * 17 % 11) / 13) }));
  const disk = new T.SphereGeometry(1, 12, 6);
  disk.scale(0.22, 0.094, 0.22);
  disk.translate(0, 0.082, 0);
  parts.push({ geometry: disk, color: new T.Color('#e8ba49') });
  const pollen = new T.IcosahedronGeometry(1, 0);
  pollen.scale(0.037, 0.036, 0.037);
  const amber = new T.Color('#dd9f32');
  const gold = new T.Color('#f7d472');
  for (let i = 0; i < 26; i++) {
    const angle = i * 2.39996;
    const r = 0.19 * Math.sqrt(i / 26);
    const matrix = new T.Matrix4().makeTranslation(Math.cos(angle) * r, 0.177 - r * 0.22, Math.sin(angle) * r);
    parts.push({ geometry: pollen, color: i % 4 === 0 ? amber : gold, matrix });
  }
  return mesh(parts);
}

export function roseHip() {
  const outer = new T.SphereGeometry(1, 12, 7);
  outer.scale(.61, 1.05, .61);
  outer.translate(0, -.34, 0);
  const calyx = new T.IcosahedronGeometry(1, 0);
  calyx.scale(.30, .16, .30);
  calyx.translate(0, -1.34, 0);
  return mesh([
    { geometry: outer, color: new T.Color('#ffffff') },
    { geometry: calyx, color: new T.Color('#413b28') },
  ]);
}
