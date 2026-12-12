export const PLANT_STRIDE = 18;
// Pack the high bytes alongside the origin so long runs retain exact 32-bit
// plant and parent IDs while the shared native/Wasm snapshot stays 18 floats.
export const plantId = (data, i) => data[i + 7] + ((data[i + 15] >> 2) & 255) * 16777216;
export const plantParent = (data, i) => data[i + 12] + (data[i + 15] >> 10) * 16777216;
export const plantOrigin = (data, i) => data[i + 15] & 3;
// Plant field 14 holds heading progress, or the last flower stalk in
// centimetres (high byte) and accumulated weathering (low byte) at rest.
export const PLANT_HEADING = 8;
export const SOIL_STRIDE = 9;
export const SNOW_DEPTH = 8;
// Leaf, flower and fruit rows carry the organ position at 2..4 and its
// attachment point on the supporting axis at 5..7.
export const SHRUB_STRIDE = 28;
export const WOODY_SEEDLING = 1;
export const ROOT_SUCKER = 2;
export const SUMMARY_SIZE = 43;
export const SNOWFALL = 41;
export const MEAN_SNOW_DEPTH = 42;
export const ROSE_PART = { crown: 0, branch: 1, root: 2, leaf: 3, flower: 4, hip: 5, leafLitter: 6, woodLitter: 7, moss: 8, fruitLitter: 9 };
export const WOOD_FIELDS = { bark: 21, strength: 22, moss: 23, moisture: 24, fungi: 25, brackets: 26, caps: 27 };
