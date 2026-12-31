//! The plants that do not get in the way, and which items look through them.

const SHEARS: &str = "minecraft:shears";

/// Every plant, without its `minecraft:`. Each has a lookalike block in this mod with the same path.
pub const PLANTS: [&str; 43] = [
    "short_grass", "tall_grass", "fern", "large_fern", "dead_bush", "bush", "firefly_bush",
    "red_shrub", "short_dry_grass", "tall_dry_grass", "leaf_litter", "hanging_roots", "seagrass",
    "tall_seagrass", "crimson_roots", "warped_roots", "nether_sprouts", "sunflower", "lilac",
    "peony", "rose_bush", "pitcher_plant", "pink_petals", "wildflowers", "spore_blossom",
    "cactus_flower", "dandelion", "open_eyeblossom", "poppy", "blue_orchid", "allium",
    "azure_bluet", "red_tulip", "orange_tulip", "white_tulip", "pink_tulip", "oxeye_daisy",
    "cornflower", "lily_of_the_valley", "wither_rose", "torchflower", "closed_eyeblossom",
    "golden_dandelion",
];

/// Whether plants can be aimed at with this in the main hand (`None` is an empty hand).
pub fn aims_at_plants(item: Option<&str>) -> bool {
    item.is_none_or(|item| item == SHEARS)
}

/// The plants the game also sinks into the ground, by up to 0.2 blocks. It goes by their vanilla
/// names, so their lookalikes have a `sunk` state of their own, with a lowered model for each step.
pub const SINKING: [&str; 4] = ["short_grass", "fern", "short_dry_grass", "tall_dry_grass"];

/// How many of the 15 steps the game sinks the plants of column (x, z) (`BlockState.getOffset`).
pub fn sunk(x: i32, z: i32) -> i64 {
    let mixed = i64::from(x.wrapping_mul(3_129_871)) ^ i64::from(z).wrapping_mul(116_129_781);
    let seed = mixed
        .wrapping_mul(mixed)
        .wrapping_mul(42_317_861)
        .wrapping_add(mixed.wrapping_mul(11))
        >> 16;
    15 - ((seed >> 4) & 15)
}

/// The lookalike of a plant's state at `pos`, both as `/setblock` writes them; `None` for any other block.
pub fn lookalike(state: &str, pos: [i32; 3]) -> Option<String> {
    let rest = state.strip_prefix("minecraft:")?;
    let path = rest.split('[').next()?;
    if SINKING.contains(&path) {
        return Some(format!("clear_swing:{path}[sunk={}]", sunk(pos[0], pos[2])));
    }
    PLANTS.contains(&path).then(|| format!("clear_swing:{rest}"))
}

/// The cells a look from `eye` along `look` goes through, nearest first, up to `reach` blocks.
pub fn cells(eye: [f64; 3], look: [f64; 3], reach: f64) -> Vec<[i32; 3]> {
    let mut cells = Vec::new();
    if !eye.iter().chain(&look).all(|value| value.is_finite()) || look == [0.0; 3] {
        return cells;
    }
    let mut pos = eye.map(|value| value.floor() as i32);
    let mut next: [f64; 3] = std::array::from_fn(|i| {
        let edge = f64::from(pos[i]) + if look[i] > 0.0 { 1.0 } else { 0.0 };
        if look[i] == 0.0 { f64::INFINITY } else { (edge - eye[i]) / look[i] }
    });
    loop {
        cells.push(pos);
        let axis = (0..3).fold(0, |best, i| if next[i] < next[best] { i } else { best });
        if next[axis] > reach || cells.len() > 64 {
            return cells;
        }
        next[axis] += (1.0 / look[axis]).abs();
        pos[axis] += if look[axis] > 0.0 { 1 } else { -1 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_empty_hand_and_shears_aim_at_plants() {
        assert!(aims_at_plants(None));
        assert!(aims_at_plants(Some(SHEARS)));
        assert!(!aims_at_plants(Some("minecraft:iron_sword")));
        assert!(!aims_at_plants(Some("minecraft:stone")));
    }

    #[test]
    fn a_lookalike_keeps_the_state() {
        let at = |state| lookalike(state, [0, 64, 0]);
        // Column (0, 0) has seed 0: sunk all the way.
        assert_eq!(at("minecraft:short_grass").as_deref(), Some("clear_swing:short_grass[sunk=15]"));
        assert_eq!(
            at("minecraft:tall_grass[half=upper]").as_deref(),
            Some("clear_swing:tall_grass[half=upper]")
        );
        assert_eq!(at("minecraft:grass_block[snowy=false]"), None);
        assert_eq!(at("other:short_grass"), None);
    }

    #[test]
    fn columns_sink_by_every_step() {
        let mut seen = [false; 16];
        for x in -20..20 {
            for z in -20..20 {
                seen[sunk(x, z) as usize] = true;
            }
        }
        assert_eq!(seen, [true; 16]);
    }

    #[test]
    fn a_look_goes_through_the_cells_in_order() {
        assert_eq!(
            cells([0.5, 1.5, 0.5], [1.0, 0.0, 0.0], 2.0),
            [[0, 1, 0], [1, 1, 0], [2, 1, 0]]
        );
        assert_eq!(cells([0.5, 1.5, 0.5], [0.0, -1.0, 0.0], 1.0), [[0, 1, 0], [0, 0, 0]]);
        assert!(cells([f64::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], 2.0).is_empty());
    }
}
