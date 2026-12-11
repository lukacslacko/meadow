use super::{unit, woody, Conditions, PatchSize, World, SUMMARY_SIZE};
use rayon::{ThreadPool, ThreadPoolBuilder};

const INITIAL_SEED: u32 = 87236419;

pub struct MeadowEngine {
    world: World,
    pool: ThreadPool,
    available: usize,
    snapshot: Vec<f32>,
}

#[repr(C)]
pub struct MeadowSnapshot {
    data: *const f32,
    count: usize,
    plants: usize,
    grid: usize,
    organs: usize,
}

fn simulation_pool(threads: usize) -> Result<ThreadPool, rayon::ThreadPoolBuildError> {
    ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(|i| format!("Meadow simulation {}", i + 1))
        .build()
}

// The desktop bridge owns the handle and calls it from one serial dispatch queue.
#[no_mangle]
pub extern "C" fn meadow_create() -> *mut MeadowEngine {
    let available = std::thread::available_parallelism().map_or(1, usize::from);
    let pool = match simulation_pool(available) {
        Ok(pool) => pool,
        Err(_) => return std::ptr::null_mut(),
    };
    let mut world = World::new(PatchSize::Woodland);
    world.reset(INITIAL_SEED);
    Box::into_raw(Box::new(MeadowEngine {
        world,
        pool,
        available,
        snapshot: Vec::new(),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn meadow_destroy(engine: *mut MeadowEngine) {
    drop(Box::from_raw(engine));
}

#[no_mangle]
pub unsafe extern "C" fn meadow_threads(engine: *const MeadowEngine) -> usize {
    (*engine).pool.current_num_threads()
}

#[no_mangle]
pub unsafe extern "C" fn meadow_available_threads(engine: *const MeadowEngine) -> usize {
    (*engine).available
}

#[no_mangle]
pub unsafe extern "C" fn meadow_set_threads(engine: *mut MeadowEngine, count: usize) -> bool {
    let state = &mut *engine;
    if count == state.pool.current_num_threads() {
        return true;
    }
    if count == 0 || count > state.available {
        return false;
    }
    match simulation_pool(count) {
        Ok(pool) => {
            state.pool = pool;
            true
        }
        Err(_) => false,
    }
}

#[no_mangle]
pub unsafe extern "C" fn meadow_reset(engine: *mut MeadowEngine, grid: u32, empty: bool) {
    let world = &mut (*engine).world;
    let patch = PatchSize::from_grid(grid);
    if world.patch != patch {
        let conditions = world.conditions;
        *world = World::new(patch);
        world.set_conditions(conditions);
    }
    if empty {
        world.reset_empty(INITIAL_SEED);
    } else {
        world.reset(INITIAL_SEED);
    }
}

#[no_mangle]
pub unsafe extern "C" fn meadow_conditions(
    engine: *mut MeadowEngine,
    rain: f32,
    sun: f32,
    temperature: f32,
    bees: f32,
) {
    (*engine).world.set_conditions(Conditions {
        rainfall: unit(rain),
        sunlight: unit(sun),
        temperature: temperature.clamp(-5.0, 32.0),
        bees: unit(bees),
    });
}

#[no_mangle]
pub unsafe extern "C" fn meadow_advance(engine: *mut MeadowEngine, days: u32) {
    let state = &mut *engine;
    state.world.advance_in_pool(days, &state.pool);
}

#[no_mangle]
pub unsafe extern "C" fn meadow_sow(
    engine: *mut MeadowEngine,
    kind: u32,
    x: f32,
    z: f32,
    count: u32,
    drought: f32,
    growth: f32,
    height: f32,
    pigment: f32,
) -> usize {
    let world = &mut (*engine).world;
    world.sow(
        kind.min(5) as u8,
        x,
        z,
        count,
        [drought, growth, height, pigment].map(unit),
    )
}

#[no_mangle]
pub unsafe extern "C" fn meadow_set_view(engine: *mut MeadowEngine, x: f32, z: f32, selected: u32) {
    (*engine).world.view = super::DisplayView { x, z, selected };
}

#[no_mangle]
pub unsafe extern "C" fn meadow_snapshot(engine: *mut MeadowEngine) -> MeadowSnapshot {
    let state = &mut *engine;
    let world = &state.world;
    let data = &mut state.snapshot;
    data.clear();
    data.reserve(
        world.display_capacity() * World::PLANT_STRIDE
            + world.soil.len() * World::SOIL_STRIDE
            + SUMMARY_SIZE,
    );
    world.append_plants(data);
    let plants = data.len() / World::PLANT_STRIDE;
    world.append_soil(data);
    let organ_start = data.len();
    world.append_shrubs(data);
    let organs = (data.len() - organ_start) / woody::STRIDE;
    data.extend_from_slice(&world.summary());
    MeadowSnapshot {
        data: data.as_ptr(),
        count: data.len(),
        plants,
        grid: world.patch.grid(),
        organs,
    }
}
