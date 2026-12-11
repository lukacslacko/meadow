use meadow_sim::{PatchSize, World};
use std::{
    env,
    process::ExitCode,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::Instant,
};

fn parameter(value: Option<String>, default: usize, max: usize) -> Option<usize> {
    value.map_or(Some(default), |s| {
        s.parse::<usize>().ok().filter(|n| (1..=max).contains(n))
    })
}

fn main() -> ExitCode {
    const USAGE: &str =
        "Usage: benchmark [years: 1–1000] [patches: 1–1024] [small|large|woodland|24m|36m] [threads per patch]";
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let mut args = env::args().skip(1);
    let (Some(years), Some(trials)) = (
        parameter(args.next(), 100, 1_000),
        parameter(args.next(), cores, 1_024),
    ) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let patch_size = match args.next().as_deref() {
        None | Some("small") => PatchSize::Small,
        Some("large") => PatchSize::Large,
        Some("24m") => PatchSize::Meadow24,
        Some("36m") => PatchSize::Meadow36,
        Some("woodland") => PatchSize::Woodland,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };

    let Some(threads) = parameter(args.next(), (cores / trials).max(1), cores) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    if args.next().is_some() {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    }
    let workers = (cores / threads).min(trials);
    let next = AtomicUsize::new(0);
    let started = Instant::now();
    let mut results = thread::scope(|scope| {
        let mut tasks = Vec::with_capacity(workers);
        for _ in 0..workers {
            tasks.push(scope.spawn(|| {
                let pool = rayon::ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()
                    .unwrap();
                let mut world = World::new(patch_size);
                let mut summaries = Vec::new();
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= trials {
                        break;
                    }
                    world.reset(87_236_419_u32.wrapping_add(index as u32 * 79_193));
                    world.advance_in_pool((years * 365) as u32, &pool);
                    summaries.push((index, world.summary()));
                }
                summaries
            }));
        }
        tasks
            .into_iter()
            .flat_map(|worker| worker.join().expect("simulation thread"))
            .collect::<Vec<_>>()
    });
    let wall_time = started.elapsed().as_secs_f64();
    results.sort_unstable_by_key(|(index, _)| *index);
    for (index, s) in results {
        println!(
            "Patch {:>3}: {:>4.0} grass, {:>4.0} daisies, {:>4.0} clover, {:>4.0} seeds, {:>2.0}% moisture, {:.0} plums (including seedlings), {:.0} woody root axes",
            index + 1, s[6], s[7], s[8], s[10], s[12] * 100.0, s[39], s[38],
        );
    }
    println!(
        "{trials} × {years} years, {threads} CPU threads per patch, {workers} concurrent patches in {wall_time:.2}s ({:.0} patch-days/s)",
        (trials * years * 365) as f64 / wall_time,
    );
    ExitCode::SUCCESS
}
