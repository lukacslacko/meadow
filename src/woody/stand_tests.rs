use super::*;

fn weather() -> Climate {
    Climate {
        temperature: 21.,
        daylight: 14.,
        sunlight: 0.79,
        wind: 0.24,
        rain: 4.,
    }
}

fn recruit(id: u32, pos: Point) -> Seedling {
    Seedling::new(id, Kind::Plum, pos, [0.53; 4], 0.38)
}

#[test]
fn a_seedling_keeps_its_leader_and_acquires_laterals_before_moss() {
    let patch = PatchSize::Woodland;
    let mut seedlings = vec![recruit(7, Point::default())];
    let mut ground = vec![Soil::BASE; patch.cells()];
    let mut roots = RootZone::EMPTY;
    let mut time = 0;
    loop {
        ground.fill(Soil::BASE);
        roots.allocate(patch, &[], &seedlings, &mut ground, &weather(), false);
        let fate = seedlings[0].advance(
            &ground[patch.cell(0., 0.)],
            &weather(),
            roots.seedling(0),
            1.,
            &WoodSpace::EMPTY,
        );
        time += 1;
        assert!(time < 500 && !matches!(fate, Fate::Dead));
        if matches!(fate, Fate::Established) {
            break;
        }
    }
    let seedling = &seedlings[0];
    let mut tree = WoodyPlant::from_seedling(seedling, 2157);
    assert_eq!(tree.id, 7);
    assert_eq!(tree.twigs.len(), 1);
    let stem = tree.twigs[0];
    assert!(
        (stem.tip.y - seedling.height).abs() < 0.0001
            && (stem.tip.x - seedling.tip().x).abs() < 0.0001
    );
    assert!((stem.radius() - (0.0014 + seedling.height * 0.013)).abs() < 0.0001);
    assert!(tree.leaves.iter().filter(|l| l.size > 0.06).count() >= 3);
    let mut spectrum = Canopies::EMPTY;
    spectrum.rebuild(patch, &[]);
    let climate = weather();
    let site = Site {
        #[cfg(not(target_arch = "wasm32"))]
        parallel: false,
        patch,
        soil: &ground,
        climate: &climate,
        canopies: &spectrum,
        solids: &WoodSpace::EMPTY,
    };
    let mut day = TreeDay::default();
    let mut saw_lateral = false;
    for _ in 0..220 {
        tree.advance(
            &site,
            Supply {
                water: 0.93,
                nitrogen: 0.94,
            },
            &mut day,
        );
        tree.measure_crown();
        if tree.twigs.iter().any(|a| a.tier > 0 && a.attached()) {
            saw_lateral = true;
            break;
        }
    }
    assert!(saw_lateral && tree.twigs.len() < 12 && tree.twigs[0].radius() < 0.022);
    let mut bark = vec![];
    tree.moss
        .as_ref()
        .unwrap()
        .append(&mut bark, tree.id, &tree.twigs[0]);
    assert!(bark.is_empty());
}

#[test]
fn shared_root_zones_account_for_siblings_and_other_species() {
    let patch = PatchSize::Woodland;
    let mut trees = vec![WoodyPlant::new(
        913,
        Kind::Yew,
        Point::default(),
        [0.5; 4],
        68315,
        true,
    )];
    let mut ground = vec![Soil::BASE; patch.cells()];
    let mut young = vec![recruit(1, trees[0].roots[5].at(0.9))];
    young[0].pos.y = 0.;
    let mut zone = RootZone::EMPTY;
    let run =
        |zone: &mut RootZone, ground: &mut [Soil], trees: &[WoodyPlant], young: &[Seedling]| {
            ground.fill(Soil::BASE);
            zone.allocate(patch, trees, young, ground, &weather(), false);
            zone.seedling(0)
        };
    let open = run(&mut zone, &mut ground, &[], &young);
    let under = run(&mut zone, &mut ground, &trees, &young);
    assert!(under.water < open.water && under.nitrogen < open.nitrogen);
    trees[0].dead_days = 1;
    let gap = run(&mut zone, &mut ground, &trees, &young);
    assert_eq!(gap.water, open.water);
    let position = young[0].pos;
    for id in 2..72 {
        young.push(recruit(id, position));
    }
    let crowded = run(&mut zone, &mut ground, &trees, &young);
    assert!(crowded.water < open.water * 0.18 && crowded.nitrogen < open.nitrogen * 0.18);
    assert_eq!(crowded.water, zone.seedling(37).water);
    let taken = ground.iter().fold((0., 0.), |(w, n), s| {
        (
            w + Soil::BASE.water - s.water,
            n + Soil::BASE.nitrogen - s.nitrogen,
        )
    });
    assert!(taken.0 > 0. && taken.1 > 0.);
    assert!(ground
        .iter()
        .all(|s| s.water >= 0.095 && s.nitrogen >= 0.032));
    let mut deaths = 0;
    for _ in 0..110 {
        run(&mut zone, &mut ground, &[], &young);
        let mut i = 0;
        young.retain_mut(|s| {
            let died = matches!(
                s.advance(
                    &ground[patch.cell(s.pos.x, s.pos.z)],
                    &weather(),
                    zone.seedling(i),
                    1.,
                    &WoodSpace::EMPTY
                ),
                Fate::Dead
            );
            i += 1;
            deaths += usize::from(died);
            !died
        });
        if young.is_empty() {
            break;
        }
    }
    assert!(deaths > 50);
}

fn fallen_log() -> Axis {
    let mut log = new_axis(None, 0., 0, 0., 0., 1.6, false, true);
    log.length = 1.6;
    log.thickness = 0.15;
    log.start = Point::new(-0.8, 0., 0.);
    log.arch = 0.;
    log.tip = log.at(1.);
    log
}

#[test]
fn seeds_and_saplings_respond_to_a_log_a_snag_and_a_reopened_seedbed() {
    let patch = PatchSize::Woodland;
    let under = Point::default();
    let beside = Point::new(0., 0., 0.40);
    let mut grove = WoodyPlants::EMPTY;
    grove.litter.branch(80, Kind::Plum, &fallen_log(), patch);
    grove.litter.settle(patch);
    grove.solids.rebuild(patch, &[], &grove.litter);
    assert!(grove
        .solids
        .blocked(1, under, Point::new(0., 0.11, 0.), 0.002));
    assert!(!grove
        .solids
        .blocked(1, beside, Point::new(0., 0.48, 0.40), 0.007));
    let seed_at = |g: &mut WoodyPlants, pos: Point| {
        g.sow(Kind::Plum, pos.x, pos.z, 1, [0.5; 4], patch);
        let s = g.seeds.last_mut().unwrap();
        s.exposure = 0.;
        s.warmth = 45.;
    };
    seed_at(&mut grove, under);
    seed_at(&mut grove, beside);
    let mut ground = vec![Soil::BASE; patch.cells()];
    for _ in 0..45 {
        ground.fill(Soil::BASE);
        grove.advance(patch, &mut ground, weather());
    }
    assert_eq!(grove.seedlings.len(), 1);
    assert_eq!(grove.seedlings[0].pos.z, beside.z);

    let mut rootling = recruit(33, under);
    rootling.height = 0.41;
    let mut under_tree = WoodyPlant::from_seedling(&rootling, 44);
    rootling.pos = beside;
    let mut beside_tree = WoodyPlant::from_seedling(&rootling, 44);
    let mut impact_litter = Litter::EMPTY;
    assert!(under_tree.struck_sapling(&grove.solids, &mut impact_litter, patch, &weather()));
    assert!(under_tree.twigs.iter().all(|a| !a.attached()));
    assert!(!beside_tree.struck_sapling(&grove.solids, &mut impact_litter, patch, &weather()));

    // Use the actual decay and contact solver until the piece softens and parts.
    let mut split = false;
    let mut reopened = false;
    for _ in 0..20_000 {
        grove.litter.advance(patch, &mut ground, &weather(), false);
        grove.litter.settle(patch);
        split |= grove.litter.solids().count() > 1;
        grove.solids.rebuild(patch, &[], &grove.litter);
        if !grove
            .solids
            .blocked(0, under, Point::new(0., 0.04, 0.), 0.0018)
        {
            reopened = true;
            break;
        }
    }
    assert!(split && reopened);

    let mut snag = WoodyPlant::new(99, Kind::Plum, under, [0.5; 4], 295, true);
    snag.dead_days = 1;
    for a in &mut snag.twigs {
        a.dead = true;
    }
    grove.solids.rebuild(patch, &[snag], &Litter::EMPTY);
    assert!(grove
        .solids
        .blocked(1, under, Point::new(0., 0.21, 0.), 0.003));
    assert!(!grove
        .solids
        .blocked(1, beside, Point::new(0., 0.22, 0.40), 0.003));
}

#[test]
fn a_lost_plum_leader_releases_a_lateral_and_sector_damage_responds_to_drought() {
    let patch = PatchSize::Woodland;
    let ground = vec![Soil::BASE; patch.cells()];
    let mut overhead = Canopies::EMPTY;
    overhead.rebuild(patch, &[]);
    let climate = weather();
    let site = Site {
        #[cfg(not(target_arch = "wasm32"))]
        parallel: false,
        soil: &ground,
        climate: &climate,
        patch,
        solids: &WoodSpace::EMPTY,
        canopies: &overhead,
    };
    let mut tree = WoodyPlant::new(2, Kind::Plum, Point::default(), [0.5; 4], 758, true);
    let original = tree.leader;
    let leader = tree.twigs[original];
    assert!((tree.twigs[0].tip.y - leader.start.y).abs() < 0.0001);
    assert!((tree.twigs[0].distal - leader.radius()).abs() < 0.0001);
    // Lose the axis and its descendants, just as a wind break propagates.
    tree.twigs[original].dead = true;
    for i in original + 1..tree.twigs.len() {
        if tree.twigs[i].parent.is_some_and(|p| tree.twigs[p].dead) {
            tree.twigs[i].dead = true;
        }
    }
    tree.flush_plum(&site, 0.);
    assert_ne!(tree.leader, original);
    assert!(!tree.twigs[tree.leader].dead && tree.twigs[tree.leader].tip_bud);
    let mut spur = *tree.twigs.last().unwrap();
    spur.age = 2100;
    tree.hydration = 0.82;
    let moist = plum::sector_loss(&spur, &tree, &site);
    tree.hydration = 0.12;
    assert!(plum::sector_loss(&spur, &tree, &site) > moist);
}

#[test]
fn dead_seedling_roots_keep_their_location_and_return_mass() {
    let mut s = recruit(10, Point::default());
    s.height = 0.19;
    let patch = PatchSize::Small;
    let mut ground = vec![Soil::BASE; patch.cells()];
    let mut roots = Vec::from(DeadRadicle::from_seedling(&s, patch));
    let mut before = Vec::new();
    for r in &roots {
        r.append(&mut before);
    }
    for _ in 0..30 {
        roots.retain_mut(|r| r.decay(&mut ground, 19.));
    }
    let mut after = Vec::new();
    for r in &roots {
        r.append(&mut after);
    }
    for (old, new) in before.chunks_exact(STRIDE).zip(after.chunks_exact(STRIDE)) {
        assert_eq!(&old[2..8], &new[2..8]);
        assert!(new[8] < old[8] && new[10] == 0.);
    }
    for _ in 0..1900 {
        roots.retain_mut(|r| r.decay(&mut ground, 19.));
    }
    assert!(roots.is_empty());
    let mass: f32 = ground.iter().map(|t| t.litter - Soil::BASE.litter).sum();
    assert!((mass - 0.02 * s.height).abs() < 0.00001);
}

#[test]
fn successive_open_grown_plum_leaders_stay_upright_while_scaffolds_spread() {
    let patch = PatchSize::Woodland;
    let ground = vec![Soil::BASE; patch.cells()];
    let mut sky = Canopies::EMPTY;
    sky.rebuild(patch, &[]);
    let climate = weather();
    let site = Site {
        #[cfg(not(target_arch = "wasm32"))]
        parallel: false,
        soil: &ground,
        patch,
        climate: &climate,
        canopies: &sky,
        solids: &WoodSpace::EMPTY,
    };
    let mut seedling = recruit(91, Point::default());
    seedling.height = 0.41;
    let mut tree = WoodyPlant::from_seedling(&seedling, 73415);
    let mut day = TreeDay::default();
    let mut leaders = 0;
    for _ in 0..6000 {
        let old = tree.leader;
        tree.advance(
            &site,
            Supply {
                water: 0.90,
                nitrogen: 0.92,
            },
            &mut day,
        );
        tree.measure_crown();
        if old != tree.leader && tree.twigs[tree.leader].parent == Some(old) {
            let dir = tree.twigs[tree.leader].direction;
            assert!(dir.y > 0.98, "open-sky leader points upward");
            leaders += 1;
            if leaders == 5 {
                break;
            }
        }
    }
    assert_eq!(leaders, 5);
    assert!(tree
        .twigs
        .iter()
        .any(|a| a.tier == 1 && a.direction.y < 0.75 && a.length > 0.15));
}

#[test]
fn a_rose_can_draw_on_its_rootstock_through_a_lean_season_then_fail_in_drought() {
    let patch = PatchSize::Large;
    let ground = vec![Soil::BASE; patch.cells()];
    let mut sky = Canopies::EMPTY;
    sky.rebuild(patch, &[]);
    let climate = weather();
    let site = Site {
        #[cfg(not(target_arch = "wasm32"))]
        parallel: false,
        soil: &ground,
        patch,
        climate: &climate,
        canopies: &sky,
        solids: &WoodSpace::EMPTY,
    };
    let mut rose = WoodyPlant::new(3, Kind::Rose, Point::default(), [0.55; 4], 730, true);
    rose.reserves = 0.96;
    let limited = Supply {
        water: 0.42,
        nitrogen: 0.10,
    };
    let mut day = TreeDay::default();
    for _ in 0..180 {
        rose.advance(&site, limited, &mut day);
        rose.measure_crown();
    }
    assert_eq!(rose.dead_days, 0);
    assert!(rose.reserves < 0.70);
    for _ in 0..365 {
        rose.advance(&site, Supply::default(), &mut day);
        if rose.dead_days > 0 {
            return;
        }
        rose.measure_crown();
    }
    panic!("the rose survived a year of warm weather without water or nitrogen");
}
