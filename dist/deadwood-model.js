import * as T from './vendor/three.module.min.js';

function triangleMesh() {
  const positions = [], colors = [];
  return {
    triangle(a, b, c, ca, cb = ca, cc = ca) {
      positions.push(...a, ...b, ...c);
      colors.push(ca.r, ca.g, ca.b, cb.r, cb.g, cb.b, cc.r, cc.g, cc.b);
    },
    geometry() {
      const geo = new T.BufferGeometry();
      geo.setAttribute('position', new T.Float32BufferAttribute(positions, 3));
      geo.setAttribute('color', new T.Float32BufferAttribute(colors, 3));
      geo.computeVertexNormals();
      return geo;
    },
  };
}

const TAU = Math.PI * 2;

export function fallenWoodGeometry(stage, random) {
  const mesh = triangleMesh();
  const sides = 16, rings = 7;
  const skin = new T.Color(['#645548', '#777670', '#766761', '#645044'][stage]);
  const fibers = new T.Color(['#a78863', '#b59a7c', '#a78266', '#a17452'][stage]);
  const dark = new T.Color('#302824');
  const grooves = [0, 1, 0, 0, .58, 0, 0, .9, .22, 0, .8, 0, .27, 0, 0, .79];
  const knots = Array.from({ length: sides }, () => random());
  const rim = [];
  const inside = [];
  for (let row = 0; row <= rings; row++) {
    const along = row / rings;
    const cross = 1 - along * .32;
    const outer = [], inner = [];
    for (let side = 0; side < sides; side++) {
      const angle = side / sides * TAU;
      const buckled = .95 + .068 * Math.sin(angle * 3 + along * 5) + .035 * Math.sin(angle * 7 - along * 9);
      const channel = .028 + stage * .027;
      const radius = cross * Math.min(1.04, buckled - grooves[side] * channel);
      const feather = row === 0 || row === rings ? (knots[side] - .5) * (.016 + stage * .016) : 0;
      const y = along - .5 + feather;
      outer.push([Math.cos(angle) * radius, y, Math.sin(angle) * radius]);
      const cavity = cross * (.48 + .075 * stage + .11 * Math.sin(angle * 3 + along * 9));
      inner.push([Math.cos(angle) * cavity, y, Math.sin(angle) * cavity]);
    }
    rim.push(outer);
    inside.push(inner);
  }

  for (let row = 0; row < rings; row++) {
    for (let side = 0; side < sides; side++) {
      const next = (side + 1) % sides;
      const open = stage >= 2 && side >= 3 && side <= (stage === 2 ? 4 : 6)
        && (row > 0 || stage === 3);
      const [a, b, c, d] = [rim[row][side], rim[row][next], rim[row + 1][next], rim[row + 1][side]];
      const patch = stage === 0 ? .06 : .19 + .40 * random();
      const tint = skin.clone().lerp(fibers, patch).multiplyScalar(.78 + .38 * random());
      const shadow = tint.clone().lerp(dark, grooves[side] * (.21 + .1 * stage));
      if (!open) {
        mesh.triangle(a, b, c, shadow, tint, tint);
        mesh.triangle(a, c, d, shadow, tint, shadow);
      }
      if (stage >= 2) {
        const [e, f, g, h] = [inside[row][side], inside[row][next], inside[row + 1][next], inside[row + 1][side]];
        if (!open) {
          const lining = dark.clone().lerp(fibers, .2 + .3 * random());
          mesh.triangle(e, g, f, lining);
          mesh.triangle(e, h, g, lining);
        } else {
          const dryEdge = fibers.clone().multiplyScalar(.78 + .3 * random());
          mesh.triangle(a, e, h, dryEdge);
          mesh.triangle(a, h, d, dryEdge);
          mesh.triangle(b, c, g, dryEdge);
          mesh.triangle(b, g, f, dryEdge);
        }
      }
    }
  }

  const endWood = new T.Color(['#c2a17b', '#b6a58f', '#9f7b57', '#855e44'][stage]);
  for (const end of [0, rings]) {
    for (let side = 0; side < sides; side++) {
      const next = (side + 1) % sides;
      const a = rim[end][side], b = rim[end][next];
      let outerA = a, outerB = b;
      for (const scale of (stage < 2 ? [.82, .56, .29, 0] : [.81, stage === 2 ? .61 : .72])) {
        const innerA = [a[0] * scale, a[1] * .97 + (end === 0 ? -.015 : .015), a[2] * scale];
        const innerB = [b[0] * scale, b[1] * .97 + (end === 0 ? -.015 : .015), b[2] * scale];
        const ring = endWood.clone().multiplyScalar((.84 + .14 * random()) * (.74 + .23 * scale));
        const edge = ring.clone().lerp(dark, .14);
        mesh.triangle(outerA, outerB, innerB, ring, ring, edge);
        mesh.triangle(outerA, innerB, innerA, ring, edge, edge);
        outerA = innerA;
        outerB = innerB;
      }
      if (stage >= 2) {
        const cavityA = inside[end][side], cavityB = inside[end][next];
        mesh.triangle(outerA, outerB, cavityB, endWood, endWood, dark);
        mesh.triangle(outerA, cavityB, cavityA, endWood, dark, dark);
      }
    }
  }
  return mesh.geometry();
}

export function bracketGeometry() {
  const mesh = triangleMesh();
  const bands = ['#514333', '#75604c', '#625343', '#9a7858', '#7c624f', '#ac9271', '#857463', '#c8b69a', '#ece2cc'];
  const points = 14;
  const at = (r, i, bottom) => {
    const a = (i / points - .5) * 2.98;
    const edge = 1 + .048 * Math.sin(a * 9) + .065 * Math.sin(a * 4.2);
    return [Math.sin(a) * r * edge, (bottom ? -.085 : .094) * (1 - r * .59) + .16 * r * r, Math.cos(a) * r * edge];
  };
  for (let row = 0; row < bands.length; row++) {
    const r0 = row / bands.length, r1 = (row + 1) / bands.length;
    const ink = new T.Color(bands[row]);
    for (let i = 0; i < points; i++) {
      const a = at(r0, i, false), b = at(r1, i, false), c = at(r1, i + 1, false), d = at(r0, i + 1, false);
      const tone = ink.clone().multiplyScalar(.91 + .11 * Math.sin(i + row * .3));
      mesh.triangle(a, b, c, tone, ink, ink);
      mesh.triangle(a, c, d, tone, ink, tone);
      if (row === bands.length - 1) {
        const e = at(1, i, true), f = at(1, i + 1, true);
        const g = [0, -.08, 0];
        mesh.triangle(e, f, g, new T.Color('#d4c5a5'));
        mesh.triangle(b, e, f, ink);
        mesh.triangle(b, f, c, ink);
      }
    }
  }
  return mesh.geometry();
}

export function littleMushroomGeometry() {
  const profile = [[0, 0], [.115, 0], [.11, .11], [.085, .52], [.13, .68], [.31, .65],
    [.49, .68], [.55, .72], [.55, .79], [.46, .94], [.29, 1.04], [.12, 1.075], [0, 1.078]];
  const geo = new T.LatheGeometry(profile.map(v => new T.Vector2(...v)), 16);
  const vertex = geo.getAttribute('position');
  const colors = new Float32Array(vertex.count * 3);
  const stem = new T.Color('#d1b98f');
  const gills = new T.Color('#a08569');
  const cap = new T.Color('#ad794b');
  const cream = new T.Color('#e0c19a');
  const ink = new T.Color();
  for (let i = 0; i < vertex.count; i++) {
    const x = vertex.getX(i), y = vertex.getY(i), z = vertex.getZ(i);
    const rad = Math.hypot(x, z), turn = Math.atan2(x, z);
    if (rad < .15 && y < .69) ink.copy(stem).multiplyScalar(.79 + .20 * y);
    else if (y < .705) ink.copy(gills).lerp(cream, .3 + .23 * Math.sin(8 * turn));
    else ink.copy(cap).lerp(cream, Math.min(.67, rad * rad * 2.0)).multiplyScalar(.93 + .072 * Math.sin(turn * 7 + y * 10));
    ink.toArray(colors, i * 3);
  }
  geo.setAttribute('color', new T.BufferAttribute(colors, 3));
  return geo;
}
