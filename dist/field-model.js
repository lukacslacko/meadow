import * as T from './vendor/three.module.min.js';

const tau = Math.PI * 2;
const v = (x, y, z) => new T.Vector3(x, y, z);
const radial = (a, r, y) => v(Math.cos(a) * r, y, Math.sin(a) * r);

// Build only a handful of shared, indexed specimens. All positions are local
// to an organ and the renderer supplies the plant's growth and orientation.
export class Sprig {
  positions = [];
  colors = [];
  faces = [];

  vertex(p, color, light = 1) {
    this.positions.push(p.x, p.y, p.z);
    this.colors.push(color.r * light, color.g * light, color.b * light);
  }

  strip(start, stride, count) {
    for (let i = start; i < start + count; i++) {
      this.faces.push(i, i + stride, i + 1, i + 1, i + stride, i + stride + 1);
    }
  }

  stem(path, base, tip, color, sides = 4) {
    const count = path.length - 1;
    let across = v(1, 0, 0);
    for (let i = 0; i <= count; i++) {
      const t = i / count;
      const axis = path[Math.min(count, i + 1)].clone().sub(path[Math.max(0, i - 1)]).normalize();
      const normal = axis.clone().cross(across).normalize();
      across = normal.clone().cross(axis);
      const radius = base + (tip - base) * t;
      const start = this.positions.length / 3;
      for (let j = 0; j <= sides; j++) {
        const a = tau * j / sides;
        this.vertex(path[i].clone().addScaledVector(across, radius * Math.cos(a))
          .addScaledVector(normal, radius * Math.sin(a)), color, .54 + .46 * t);
      }
      if (i < count) this.strip(start, sides + 1, sides);
    }
  }

  // Two folded surfaces meet at a raised midrib. Alternate the outline to
  // make small teeth, and turn the edges with the leaf rather than the stem.
  leaf(origin, yaw, reach, rise, width, arch, twist, color, steps = 5, teeth = 0) {
    for (let i = 0; i <= steps; i++) {
      const t = i / steps, lobe = Math.sin(Math.PI * t);
      const mid = origin.clone().add(radial(yaw, reach * t, rise * t + lobe * arch));
      const w = width * lobe ** .76 * (1 - (i % 2) * teeth);
      const start = this.positions.length / 3;
      for (let j = -1; j <= 1; j++) {
        const tilt = j * t * twist - .22;
        const p = radial(yaw + Math.PI / 2, j * w, j ? w * tilt : 0);
        this.vertex(p.add(mid), color, (.52 + t * .54) * (j ? .87 + .13 * tilt : 1.18));
      }
      if (i < steps) this.strip(start, 3, 2);
    }
  }

  geometry() {
    const geo = new T.BufferGeometry();
    geo.setAttribute('position', new T.Float32BufferAttribute(this.positions, 3));
    geo.setAttribute('color', new T.Float32BufferAttribute(this.colors, 3));
    geo.setIndex(this.faces);
    geo.computeVertexNormals();
    return geo;
  }
}

export function flowerStem(kind, dry, variant, rng) {
  const mesh = new Sprig();
  const daisy = kind === 1;
  const bend = dry ? .07 + rng() * .44 : .03 + .17 * rng();
  const elbow = .31 + rng() * .42;
  const crook = dry && variant % 3 !== 0;
  const side = rng() * .15 - .075;
  const sway = .02 + rng() * .054;
  const path = [];
  for (let i = 0; i <= 10; i++) {
    const t = i / 10, u = Math.max(0, (t - elbow) / (1 - elbow));
    const kick = crook ? .55 * u + .45 * t * t : t * t;
    path.push(v(bend * kick + sway * Math.sin(5.5 * t), t - (crook ? .29 : .055) * u * u,
      side * t + .033 * Math.sin(t * 8 + 3 * side) * t));
  }
  const stem = new T.Color(dry ? '#c4a477' : '#768743');
  mesh.stem(path, daisy ? .0053 : .0068, dry ? .0029 : .0037, stem, 5);
  const leaves = dry ? 2 + variant % 4 : daisy ? 6 : 3;
  for (let n = 0; n < leaves; n++) {
    const a = n * 2.4 + rng();
    const start = path[Math.floor(1 + n * 7 / leaves)];
    const length = (.10 + .12 * rng()) * (1 - .4 * n / leaves);
    if (dry || daisy) {
      const color = new T.Color(dry ? '#94724e' : '#65843c');
      mesh.leaf(start, a, dry ? length * .5 : length, (dry ? -.76 : .52) * length,
        length * (dry ? .075 : .14), .036, rng() - .5, color, 6, .37);
    } else {
      const joint = start.clone().add(radial(a, length * .86, .053));
      mesh.stem([start, joint], .003, .002, stem, 3);
      for (let j = -1; j <= 1; j++) {
        mesh.leaf(joint, a + j * 1.08, .095, .03 * j, .054, .021, .31 * j,
          new T.Color(j ? '#52743b' : '#658442'), 4);
      }
    }
  }
  const geo = mesh.geometry();
  geo.userData.tip = path[10];
  geo.userData.tangent = path[10].clone().sub(path[9]).normalize();
  return geo;
}

export function spentHead(daisy, stripped, rng) {
  const mesh = new Sprig();
  const chaff = new T.Color('#d5b783');
  const core = new T.Color(daisy ? '#75432b' : '#7d4c3d');
  const r = daisy ? .69 : .55;
  mesh.stem([v(0,-.18,0),v(0,.14,0),v(0,daisy ? .34 : .83,0)], .32, .17, core, 7);
  // The cup can persist after individual seeds and papery bracts have gone.
  const count = stripped ? 10 : daisy ? 29 : 38;
  for (let i = 0; i < count; i++) {
    const a = 2.39996 * i;
    const f = i / count;
    const spread = r * (daisy ? Math.sqrt(f) : Math.sin(f * 2.34 + .6)) * (.68 + rng() * .42);
    const base = v(0, daisy ? .03 : f * .85, 0);
    const up = daisy ? .38 - .32 * f : .38 - .55 * f;
    const tint = core.clone().lerp(chaff, .07 + rng() * .56 + f * .24);
    mesh.leaf(base, a, spread, stripped ? -.36 * rng() : up + .3 * (rng() - .5), .069, .11, rng() - .5, tint, 2);
    if (i % 4 === 0) mesh.leaf(base, a + .1, spread, -.33 - .42 * rng(), .083, .21, .6, chaff, 3);
  }
  return mesh.geometry();
}

export function grassPanicle(spikelets, rng) {
  const mesh = new Sprig(), stalk = new T.Color('#d6c597');
  const at = t => v(t * t * .064, t * .365, .013 * Math.sin(t * 4));
  mesh.stem(Array.from({length: 6}, (_, i) => at(i / 5)), .0033, .0007, stalk, 3);
  for (let i = 0; i < spikelets; i++) {
    const t = i / spikelets, a = 2.4 * i + rng() * .59;
    const base = at(t);
    const end = base.clone().add(radial(a, (.078 - .065 * t) * (.52 + rng() * .67), .05 + rng() * .046));
    mesh.stem([base, end], .0014, .0008, stalk, 3);
    const sheath = new T.Color(rng() > .4 ? '#d6b776' : '#a89667');
    for (let j = 0; j < 3; j++) {
      mesh.leaf(end, a + j * 2.4, j ? .008 : .019, .024 + rng() * .038, .006, .005, .21, sheath, 2);
    }
  }
  return mesh.geometry();
}
