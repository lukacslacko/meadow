# Meadow Simulator

The 12 × 12 m temperate patch starts with a European plum, a common yew, a dog rose, rhizomatous grass, oxeye daisies, and red clover. The simulation opens on June 6 of year 1. The date and year are shown in the expanded view and in macOS full screen. Play at 0.25× to 365× speed, advance a day, or jump up to 100 years. At 1×, playback advances one simulated day per real second. Click a plant to inspect its life stage and inherited traits. In **Soil**, click a location to sample moisture, canopy shade, stem cover, nutrients, and decomposer activity.

Choose **Reset** and use **Patch size** to switch between 12 × 12 m, 6 × 6 m, and 2.4 × 2.4 m. To start on bare soil, choose **Start empty**. This clears plants and seeds while keeping the current climate settings. Choose **Sow seeds** and **Place on patch** to start a colony from one area. Plum can be sown on the 12 × 12 m patch, and yew on either of the two larger patches. The planted 6 × 6 m patch starts with one established dog rose.

Grass grows a flowering stem with a swollen leaf sheath around the developing head. The green head gradually emerges and opens, then changes color as its seeds ripen. Warmth, moisture, and light affect how quickly each shoot progresses. [USDA grass seed growth stages](https://www.rma.usda.gov/sites/default/files/handbooks/2021-25035-Grass-Seed.pdf#page=38)

## Snow

Precipitation falls as snow below freezing and can mix with rain just above it. Snow accumulates on the ground, settles, and melts as the temperature rises. Sunny spots clear earlier than shaded ones, and meltwater adds to local soil moisture. The weather tooltip reports snowfall in water-equivalent millimeters and average snow depth. In **Soil** view, click a spot to read its snow depth. The model uses approximate daily melt rates. [USGS snow and melt model](https://pubs.usgs.gov/sir/2008/5006/pdf/SIR2008-5006.pdf#page=103)

## Camera controls

**Orbit** gives an outside perspective view. Drag to orbit, scroll to move the camera closer or farther away, and click a plant to inspect it. **Soil** shows the subsurface map.

Choose **Walk** for an eye-level view. Use **WASD**, the arrow keys, or the on-screen arrows to move. Drag or use **Shift + arrow keys** to look around. The camera follows the ground inside the patch. Switch back to **Orbit** to return to your previous outside viewpoint. The reset-camera button resets the current view.

## Plum, moss, and yew

Choose **Species → European plum → Inspect** to see the tree's organs, including individual leaves, flowers, live and fallen fruit, branches, and branching roots. The plum is based on the self-fertile ‘Victoria’ cultivar. Winter chilling and subsequent warmth open the buds. A single tree can set fruit, and visiting bees increase the chance of pollination. Fallen ripe plums leave one pit each, and some pits are carried farther by passing wildlife. Seedlings inherit varied traits within this simplified self-fertile plum model. [RHS cultivar profile](https://www.rhs.org.uk/plants/86954/prunus-domestica-victoria-d/details) · [European plum pollination field study](https://research.wur.nl/en/publications/flowering-and-pollination-studies-with-european-plum-prunus-domes/)

Woody seeds can germinate near living adults after enough chilling and warm, moist days. Some wild pits are eaten or decay before they germinate. A germinating plum starts with one slender, leafy stem. The same stem thickens as it supports more shoots. Side buds form the first scaffold limbs, and a surviving lateral can become the leader after a break. Mature crowns continue making shoots, shedding shaded or drought-stressed limbs, and replacing old fruiting wood. Young, smooth stems acquire moss only after the bark has developed under suitable conditions. [Plum shoot architecture](https://doi.org/10.1111/nph.13204) · [University of California plum and prune guide](https://ipm.ucanr.edu/home-and-landscape/pruning-plum-and-prune-trees/)

Roots of plums, yews, roses, and their seedlings draw from a shared daily supply of water and mineral nitrogen. The model groups the 12 cm soil cells into 48 cm feeding zones for the fine roots. Crowded roots receive a smaller share, and grass and flower cover also affects the available supply. Seedlings can persist as small stems in shade, exhaust their reserves and die, or grow into a gap. Dead roots thin in place and return material to the soil. The uptake and mortality rates are approximate. [Central European field experiment on belowground competition](https://doi.org/10.1007/s10342-010-0473-1) · [Temperate forest study on light and seedling mortality](https://onlinelibrary.wiley.com/doi/10.1111/jvs.12992)

The lower trunk has separate bark cells for moisture and moss cover. Rain wets each cell, and low bark also picks up moisture from the soil. Light, temperature, and airflow control drying, so south-facing bark usually dries faster in this northern-hemisphere model. Click **View trunk** for a close-up, then use the compass and the inspector's four readings to compare sides. The model represents one kind of moss. Real distributions also depend on bark chemistry, slope, and species. [Latvian field study](https://eeb.lu.lv/EEB/2006/Mezaka.shtml)

Common yew is a compact evergreen in this patch. Each sampled needle has its own age and can be shed after stress or senescence. Yew reproduction currently starts from sown seed. The model covers growth, needle turnover, rooting, and decomposition. [RHS common yew profile](https://www.rhs.org.uk/plants/18001/i-taxus-baccata-i/details)

## Dog rose

Click the rose or choose **Species → Dog rose → Inspect** to inspect its branches, roots, compound leaves, flowers, hips, and hydration. **Soil** projects the branching roots onto the moisture map. The planted 6 × 6 m patch starts in bloom. Advancing through warm weather lets pollinated flowers form green hips that ripen to red.

Each woody axis grows from an attachment point and can die back independently. Old dog rose canes die back and can be replaced by basal shoots that branch at new angles when the roots have enough reserves. Each leaf expands, casts shade, and detaches once it has wilted far enough. Strong gusts can snap live branches, and dead branches become brittle and break over time. Fallen leaves and wood remain visible as they decay at their landing sites. Dead roots stay underground and thin as they break down. Bees carry pollen between individual flowers. Fertilized flowers develop individual hips that can release seeds. Root segments take up water and nitrogen from local cells, and low stems reduce the space available for neighboring plants.

Decay responds to local soil moisture, temperature, and decomposer activity. Leaves decay sooner than coarse wood in the model, and fine root segments decay sooner than thicker roots. The rates are approximate. An in situ comparison found slower decay for the finest woody-plant roots than for leaf litter across 35 temperate species. [Sun et al., 2018](https://pmc.ncbi.nlm.nih.gov/articles/PMC6187159/) The shrub uses a finite set of potential branch and leaf sites, with growth and survival driven by local conditions. Root geometry stores depth, while water and nutrient uptake use the shared 12 cm soil columns. Sown rose seeds start after a modeled cold treatment. Seeds released by hips accumulate their own exposure to cold before germinating. Botanical references [Kew's dog rose entry](https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:731955-1/general-information) and [NC State Extension's rose morphology](https://plants.ces.ncsu.edu/plants/rosa/).

## Fallen wood

Brittle canes and slender branches can split into two or three pieces on impact. Small pieces can roll or shift sideways into a lower resting position. Large pieces rest on the terrain and against older wood. Landings and disappearing supports trigger local checks, and the full patch settles at least every 14 simulated days. Playback and time jumps use the same resting poses.

The current solid parts of a log or standing snag block emerging seedlings and young shoots. Wood that falls or settles onto a sapling can break it. As fragments split, shrink, and move, seeds can establish in the gaps that actually open.

Rain, local soil moisture, shade, and contact with the ground affect decay. Bark weathers and peels, rotten wood loses strength, and larger pieces can develop cavities, flatten, and break again. Fragments retain their remaining biomass and eventually return it to local soil litter. The visible stages are loosely based on field descriptions of coarse woody debris. [Forest Service downed wood field guide](https://research.fs.usda.gov/sites/default/files/2024-09/wo-v9-4_sep2024_fg_nfi_natl.pdf#page=192)

Moss grows on moist wood. Fungal colonization helps break wood down, and the simulation draws shelf fungi and short-lived gilled mushrooms when their growth conditions are met. These are simplified groups informed by studies of European deadwood. Click a larger piece of fallen wood to see how much bark and strength it retains and how much moss and fungus has colonized it. [European deadwood fungi and bryophytes study](https://doi.org/10.1016/j.biocon.2006.02.004) · [Fungal succession on fallen beech](https://repository.naturalis.nl/pub/531930)

## macOS app

Unzip the macOS download and open **Meadow Simulator.app** on an Apple Silicon Mac running macOS 14 or later. The app runs locally. Its web view draws the 3D scene and the simulation runs as native Rust in the macOS process.

Choose **Jump ahead** to set the CPU thread count. The app defaults to all available CPU cores. Independent soil strips, herb populations, woody plants, and ground litter can advance concurrently. Workers finish each simulated day together so that the next day starts with consistent light, water, seeds, and fallen wood. The GPU draws the scene. The benchmark below times the native simulation with drawing and progress updates excluded.

To build the app on a Mac with Rust and the Xcode command-line tools, run `bash desktop/build.sh`. The default output is `target/Meadow Simulator.app`.

## Run in a browser

From this directory, serve the included build with any static HTTP server. For example, run `python3 -m http.server 8000 --directory dist --bind 127.0.0.1` and open http://127.0.0.1:8000. Use a browser with WebGL 2.

To rebuild the simulation with a standard Rust toolchain:

```sh
rustup target add wasm32-unknown-unknown
cargo build --release --lib --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/meadow_sim.wasm dist/meadow.wasm
```

The native benchmark accepts years, patch count, patch size, and threads per patch. With no arguments it runs one small patch per available core for 100 years. These commands compare a single thread with all available cores on the same 12 × 12 m patch.

```sh
cargo run --release --bin benchmark -- 100 1 woodland 1
cargo run --release --bin benchmark -- 100 1 woodland
```

On a 12-core Apple M2 Pro, a release build took 50 seconds to advance the default 12 × 12 m patch by 100 years with 12 workers. Version 1.8 took 240 seconds with the same starting seed (87236419) and worker count. This comparison includes both the engine changes and the different stand that develops under the new growth model.

## Model

Rust advances one simulated day at a time. The desktop engine divides the soil into strips and runs soil and plant updates in parallel. Each strip reads the previous day's neighboring soil moisture. A coordinated step handles pollination and commits seed and rhizome movement across strips before the next day. A seeded run produces the same result at every native thread count. Each shoot or flower has its own lifecycle and genotype. Grass spreads through rhizome daughters and seeds. Flowers require pollen carried by visiting bees between plants of the same species. A local grid tracks soil moisture and shade. Each plant accumulates its own growth, seed development, and exposure to cold, and loses foliage gradually. Seeds need enough moisture and warmth to germinate, and dormant plants need sustained warmth and moisture to regrow. A continuous annual daylight and weather model provides the changing conditions. Dead material gradually becomes litter. Fungi, bacteria, and earthworms are modeled as cell-level populations or activity. Decomposition moves part of litter into soil organic matter and plant-available nutrients. Visiting birds reduce the worm populations in individual cells.

Seeds inherit four continuous traits with variation. Shoots from rhizomes share the parent genotype. Drought tolerance and growth traits affect survival and reproduction. These are simplified ecological relationships for experimentation. The model uses a seeded temperate climate and normalized soil indices. All patch sizes use 12 cm soil cells. The 12 × 12 m patch has 10,000 cells and room for up to 155,000 grass and flower entities alongside the woody organs. The 6 × 6 m patch has 2,500 cells and room for up to 38,750 concurrent shoots, plants, seeds, and pieces of standing litter. The 2.4 × 2.4 m patch has 400 cells and room for 6,200 entities. The browser build advances the same model in one worker. WebGL draws instanced vegetation and shadows on the GPU. Fast-forward pauses drawing and renders the completed state.

Ecology references include experiments on [temperature and water availability during germination](https://pmc.ncbi.nlm.nih.gov/articles/PMC9315726/) and [cold acclimation in grass under different day lengths](https://pmc.ncbi.nlm.nih.gov/articles/PMC9828680/), plus the [Penn State Extension guide to cool-season grasses](https://extension.psu.edu/the-cool-season-turfgrasses-basic-structures-growth-and-development) and the [USDA NRCS Soil Biology Primer](https://www.nrcs.usda.gov/resources/education-and-teaching-materials/soil-biology-primer).

## License

The simulator source is licensed under the [MIT License](LICENSE). Three.js, Instrument Serif, and DM Sans retain their licenses in [`dist/vendor`](dist/vendor).
