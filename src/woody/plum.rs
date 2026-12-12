// One axis represents one shoot, from its bud scar to its terminal bud.
// A lateral or terminal flush makes new wood at an existing node.
use super::{exposure, new_axis, unit, Attachment, Axis, Flower, Leaf, Point, Site, WoodyPlant};

impl WoodyPlant {
    pub(super) fn plum_shape(&mut self) {
        for a in &mut self.twigs {
            a.distal = (a.radius() * 0.26).clamp(0.0012, 0.005);
            a.tip_bud = !a.dead;
            a.laterals = 0;
            a.supported_shoots = u32::from(!a.dead);
        }
        for i in (1..self.twigs.len()).rev() {
            let a = self.twigs[i];
            if a.broken {
                continue;
            }
            if let Some(parent) = a.parent {
                let base = &mut self.twigs[parent];
                base.supported_shoots += a.supported_shoots;
                if a.attach > 0.98 {
                    base.distal = base.distal.max(a.radius()).min(base.radius());
                    base.tip_bud = false;
                } else if !a.dead {
                    base.laterals = base.laterals.saturating_add(1);
                }
            }
        }
    }

    pub(super) fn flush_plum(&mut self, site: &Site, vigor: f32) {
        self.plum_shape();
        if self.dead_days > 0 {
            return;
        }
        if self.twigs[self.leader].dead {
            // A surviving lateral nearest the upper canopy can assume apical control.
            if let Some((i, _)) = self
                .twigs
                .iter()
                .enumerate()
                .filter(|(_, a)| !a.dead && a.tip_bud && a.length > 0.015)
                .max_by(|(_, a), (_, b)| {
                    (a.tip.y + 0.23 * a.slope).total_cmp(&(b.tip.y + 0.23 * b.slope))
                })
            {
                self.leader = i;
            }
        }
        let maturity = unit(self.foliage / 420. + self.top.y / 14.);
        self.flush += vigor * self.crown_light * (0.082 + 0.23 * maturity);
        if self.flush < 1. || site.climate.daylight < 10.8 {
            return;
        }
        self.flush -= 1.;
        let height_goal = 4.8 + 1.8 * self.genes[2];
        let leader = self.twigs[self.leader];
        let top_room = unit((height_goal - leader.tip.y) / 1.8);
        let extend_leader = !leader.dead
            && leader.tip_bud
            && (leader.laterals > 0 || leader.tip.y < 0.60)
            && leader.length > leader.target * 0.68
            && leader.maturation > 58. + 26. * (1. - self.genes[1])
            && self.rng.next() < 0.49 * top_room + 0.06;
        let mut parent = self.leader;
        let mut candidate = None;
        if !extend_leader {
            // Weighted sampling without constructing a bud list. Bare inner wood
            // can break a dormant bud after a limb falls or the canopy opens.
            let mut total = 0.;
            for (i, a) in self.twigs.iter().enumerate() {
                if a.dead
                    || a.maturation < 21.
                    || a.length < 0.08
                    || a.length < a.target * 0.50
                    || a.laterals >= 4
                {
                    continue;
                }
                let radius =
                    ((a.tip.x - self.crown.x).powi(2) + (a.tip.z - self.crown.z).powi(2)).sqrt();
                let room = unit((3.7 + self.genes[2] - radius) / 1.5);
                let sky = site.canopies.light(a.tip, self.id);
                let upper = unit(a.tip.y / self.top.y.max(0.1));
                let outer = unit(radius / (self.breadth2.sqrt() + 0.1));
                let lit_surface = 0.055 + 0.79 * upper * upper + 0.16 * outer;
                // Subapical buds establish the scaffolds. Strong light also
                // releases dormant buds on surviving wood after a canopy opening.
                let scaffold = if a.tier == 0 && a.laterals < 2 && a.tip.y > 0.46 {
                    18.
                } else {
                    1.
                };
                let weight =
                    room * sky * lit_surface * scaffold * if a.tip_bud { 1.0 } else { 0.32 }
                        / (1. + f32::from(a.laterals) * 1.7);
                total += weight;
                if weight > 0. && self.rng.next() * total < weight {
                    candidate = Some(i);
                }
            }
            let Some(chosen) = candidate else { return };
            parent = chosen;
        }
        let base = self.twigs[parent];
        let continuation = extend_leader
            || (parent != self.leader
                && base.tier != 0
                && base.tip_bud
                && base.maturation > 48.
                && self.rng.next() < if base.tier == 1 { 0.64 } else { 0.42 });
        let attach = if continuation {
            1.
        } else {
            (0.32 + 0.16 * f32::from(base.laterals) + self.rng.next() * 0.18).min(0.94)
        };
        let (yaw, slope) = if extend_leader {
            // New wood reorients upward after each flush. A lateral released by
            // damage retains a bend at the old fork and turns toward open sky.
            let probe = |x, z| {
                site.canopies.light(
                    Point::new(base.tip.x + x, base.tip.y + 0.10, base.tip.z + z),
                    self.id,
                )
            };
            let turn = self.rng.next() * super::TAU;
            let x = base.direction.x * 0.24
                + 0.045 * turn.cos()
                + 0.33 * (probe(0.55, 0.) - probe(-0.55, 0.));
            let z = base.direction.z * 0.24
                + 0.045 * turn.sin()
                + 0.33 * (probe(0., 0.55) - probe(0., -0.55));
            (z.atan2(x), 1. / (1. + x * x + z * z).sqrt())
        } else if continuation {
            (
                base.yaw + (self.rng.next() - 0.5) * 1.18,
                (base.slope * 0.64 + (self.rng.next() - 0.28) * 0.60).clamp(-0.24, 0.90),
            )
        } else {
            (
                base.yaw + 1.15 + f32::from(base.laterals) * 2.39996 + self.rng.next() * 0.76,
                (0.23 + self.rng.next() * 0.54 - 0.17 * unit(base.tip.y / height_goal))
                    .clamp(-0.12, 0.83),
            )
        };
        let tier = if continuation {
            base.tier
        } else {
            base.tier.saturating_add(1).min(5)
        };
        let length = if extend_leader {
            0.28 + 0.47 * top_room
        } else if base.tier == 0 {
            0.52 + 0.45 * self.rng.next()
        } else {
            (0.16 + 0.56 * self.rng.next()) / (1. + 0.15 * f32::from(tier))
        };
        let mut shoot = new_axis(
            Some(parent),
            attach,
            tier,
            yaw,
            slope,
            length
                * (0.14 + 0.86 * unit((height_goal - base.tip.y) / 1.25))
                * (0.57 + 0.43 * self.vigor)
                * (0.86 + 0.3 * self.genes[1]),
            false,
            false,
        );
        shoot.start = base.at(attach);
        shoot.length = 0.014;
        shoot.arch = if extend_leader { 0.07 } else { 0.16 };
        shoot.thickness = if extend_leader { 0.0046 } else { 0.0033 };
        shoot.tip = shoot.at(1.);
        if site
            .solids
            .blocked(self.id, shoot.start, shoot.tip, shoot.radius())
        {
            return;
        }
        let i = self.twigs.len();
        self.twigs.push(shoot);
        let nodes = (3. + shoot.target * 8.) as usize;
        for j in 0..nodes {
            let turn = yaw + j as f32 * 2.39996;
            self.leaves.push(Leaf {
                node: Attachment {
                    axis: i,
                    t: 0.24 + 0.72 * j as f32 / (nodes - 1) as f32,
                    yaw: turn,
                    offset: Point::new(turn.cos() * 0.011, 0.002, turn.sin() * 0.011),
                },
                size: 0.,
                greenness: 1.,
                age: 0,
                threshold: 0.35 + 0.53 * self.rng.next(),
            });
        }
        if !extend_leader {
            for j in 0..2 {
                self.flowers.push(Flower {
                    node: Attachment {
                        axis: i,
                        t: 0.36 + j as f32 * 0.43,
                        yaw: yaw + j as f32 * 2.4,
                        offset: Point::new(0., 0.008, 0.),
                    },
                    growth: 0.,
                    pollen: None,
                    delay: 9. + 16. * self.rng.next(),
                    age: 0,
                });
            }
        }
        if extend_leader {
            self.leader = i;
        }
        self.renewals = self.renewals.saturating_add(1);
        self.plum_shape();
        if self.twigs.len() > 96
            && self.twigs.iter().filter(|a| a.broken).count() * 3 > self.twigs.len()
        {
            self.prune_empty_slots();
        }
    }

    fn prune_empty_slots(&mut self) {
        // Children always follow parents. Preserve organ attachments and the
        // identities of live limbs while reclaiming old, completely shed wood.
        let mut remap = vec![usize::MAX; self.twigs.len()];
        let mut next = 0;
        for (i, a) in self.twigs.iter().enumerate() {
            if i == 0 || !a.broken {
                remap[i] = next;
                next += 1;
            }
        }
        let mut i = 0;
        self.twigs.retain_mut(|a| {
            let keep = remap[i] != usize::MAX;
            i += 1;
            if keep {
                a.parent = a.parent.map(|p| remap[p]);
            }
            keep
        });
        let remap_node = |node: &mut Attachment| {
            node.axis = remap[node.axis];
            node.axis != usize::MAX
        };
        self.leaves.retain_mut(|v| remap_node(&mut v.node));
        self.flowers.retain_mut(|v| remap_node(&mut v.node));
        self.hips.retain_mut(|v| remap_node(&mut v.node));
        self.leader = remap[self.leader];
        if self.leader == usize::MAX {
            self.leader = 0;
        }
    }
}

pub(super) fn grow_axis(
    axis: &mut Axis,
    start: Point,
    gain: f32,
    site: &Site,
    id: u32,
    stature: f32,
) -> bool {
    let old = *axis;
    axis.grow(start, gain, 0.043);
    axis.maturation = (axis.maturation + gain).min(200.);
    let class_radius: f32 = match axis.tier {
        0 => 0.23,
        1 => 0.115,
        2 => 0.056,
        _ => 0.020,
    };
    let max_radius = class_radius.min(0.0045 + 0.008 * (axis.supported_shoots as f32).sqrt());
    let radial_gain =
        (0.000060 / (1. + f32::from(axis.tier) * 0.72)) * (1. - unit(axis.radius() / max_radius));
    axis.thickness += gain * radial_gain * (0.55 + 0.45 * unit(stature / 2.));
    if axis.radius() < 0.036
        && (axis.age < 500 || axis.start.y < 1.5)
        && site.solids.hits_stem(id, axis)
    {
        // Fallen wood can crush an existing stem. A blocked elongation dies
        // back to its bud scar and a different lateral may subsequently flush.
        *axis = old;
        axis.dead = true;
        return site.solids.hits_stem(id, axis);
    }
    false
}

pub(super) fn sector_loss(axis: &Axis, tree: &WoodyPlant, site: &Site) -> f32 {
    if axis.tier == 0 && axis.parent.is_none() {
        return 0.;
    }
    let drought = unit((0.51 - tree.hydration) / 0.44);
    let wood_age = f32::from(axis.age) / 365.;
    let spur = axis.tier >= 2 && axis.tip_bud;
    let aged = unit((wood_age - if spur { 3. } else { 11. }) / if spur { 5. } else { 18. });
    if aged == 0. && drought == 0. {
        return 0.;
    }
    let exposure = exposure(site.soil, site.patch, axis.tip, site.climate.sunlight)
        * site.canopies.light(axis.tip, tree.id);
    let inner = unit(1. - axis.tip.y / (tree.twigs[tree.leader].tip.y + 0.30));
    let shade = (1. - exposure) * (0.25 + 0.75 * inner);
    let stress =
        aged * (0.00016 + 0.00053 * shade) + drought * drought * (0.00007 + 0.00040 * shade);
    let framework = if axis.tier == 0 {
        0.065
    } else if axis.tier == 1 {
        0.30
    } else {
        1.
    };
    stress * framework * (0.23 + 0.77 * unit((site.climate.temperature - 3.) / 17.))
}
