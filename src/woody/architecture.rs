use super::{anchor, new_axis, unit, Axis, Kind, Point, Rng, TAU};

pub(super) fn crown(
    rng: &mut Rng,
    origin: Point,
    height: f32,
    kind: Kind,
    grown: bool,
) -> Vec<Axis> {
    let mut axes = Vec::new();
    let stature = 0.85 + height * 0.30;
    if kind == Kind::Plum && !grown {
        let mut stem = axis(
            None,
            0.,
            0,
            rng.next() * TAU,
            0.9992,
            0.59 * stature,
            0.007,
            false,
        );
        stem.arch = 0.028;
        axes.push(stem);
    } else if kind == Kind::Plum {
        axes.push(axis(
            None,
            0.0,
            0,
            rng.next() * TAU,
            0.9987,
            3.72 * stature,
            0.185,
            grown,
        ));
        axes[0].arch = 0.025;
        for i in 0..9 {
            let fraction = i as f32 / 8.0;
            let yaw = i as f32 * 2.39996 + (rng.next() - 0.5) * 0.73;
            let length = (1.94 - fraction * 0.89 + rng.next() * 0.45) * stature;
            let slope = 0.29 + rng.next() * 0.28 + fraction * 0.08;
            axes.push(axis(
                Some(0),
                0.29 + fraction * 0.59,
                1,
                yaw,
                slope,
                length,
                0.071 - fraction * 0.033,
                grown,
            ));
        }
        for i in 0..3 {
            let turn = 0.5 + i as f32 * 2.39996 + rng.next() * 0.3;
            axes.push(axis(
                Some(0),
                if i == 2 { 1.0 } else { 0.87 + i as f32 * 0.075 },
                2,
                turn,
                if i == 2 {
                    0.988
                } else {
                    0.55 + rng.next() * 0.31
                },
                if i == 2 {
                    0.52
                } else {
                    0.24 + rng.next() * 0.25
                },
                0.015,
                grown,
            ));
        }
        fork(rng, &mut axes, 1, 5, kind, grown);
        fork(rng, &mut axes, 2, 3, kind, grown);
        fork(rng, &mut axes, 3, 2, kind, grown);
    } else {
        for i in 0..7 {
            let yaw = i as f32 * 2.39996 + rng.next() * 0.42;
            let slope = if i == 0 {
                0.94
            } else {
                0.49 + rng.next() * 0.36
            };
            let length = (0.97 + 0.72 * rng.next() + slope * 0.4) * stature;
            axes.push(axis(None, 0.0, 0, yaw, slope, length, 0.025, grown));
        }
        fork(rng, &mut axes, 0, 6, kind, grown);
        fork(rng, &mut axes, 1, 4, kind, grown);
        fork(rng, &mut axes, 2, 2, kind, grown);
    }
    position(&mut axes, origin);
    axes
}

fn fork(rng: &mut Rng, axes: &mut Vec<Axis>, tier: u8, count: usize, kind: Kind, grown: bool) {
    for parent in 0..axes.len() {
        let base = axes[parent];
        if base.tier != tier {
            continue;
        }
        for j in 0..count {
            let fraction = j as f32 / (count - 1) as f32;
            let sign = if (parent + j) % 2 == 0 { -1.0 } else { 1.0 };
            let yaw = base.yaw + sign * (0.27 + rng.next() * 1.18);
            let slope = (base.slope * 0.64 + (rng.next() - 0.39) * 0.82).clamp(-0.42, 0.87);
            let attach = 0.29 + fraction * 0.65 - rng.next() * 0.08;
            let length = base.target * (0.34 + rng.next() * 0.42) * (1.0 - fraction * 0.29);
            let thickness = if kind == Kind::Plum {
                [0.023, 0.009, 0.003][tier as usize - 1]
            } else {
                [0.012, 0.005, 0.0018][tier as usize]
            };
            let branch = axis(
                Some(parent),
                attach,
                tier + 1,
                yaw,
                slope,
                length,
                thickness,
                grown,
            );
            axes.push(branch);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn axis(
    parent: Option<usize>,
    attach: f32,
    tier: u8,
    yaw: f32,
    slope: f32,
    length: f32,
    radius: f32,
    grown: bool,
) -> Axis {
    let mut axis = new_axis(parent, attach, tier, yaw, slope, length, false, grown);
    axis.thickness = radius;
    axis.girth = if radius > 0.05 { 0.77 } else { 1.0 };
    axis.arch = if tier > 1 { 0.17 } else { 0.11 };
    if grown {
        axis.length = length * (0.90 + 0.07 * unit((yaw.sin() + 1.0) * 0.5));
    }
    axis
}

pub(super) fn position(axes: &mut [Axis], origin: Point) {
    for i in 0..axes.len() {
        let (start, _, _) = anchor(axes, i, origin);
        axes[i].start = start;
        axes[i].tip = axes[i].at(1.0);
    }
}
