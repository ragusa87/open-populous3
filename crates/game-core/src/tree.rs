//! Trees: the tribes' wood. Each has a size 0-4, the pieces of wood it can still give; a tree at
//! size 0 stays in place, invisible, and grows back one size at a time. Set on fire (lightning), it
//! gives no wood and its `size` drains continuously towards 0 over `BURN_TICKS`, usually reaching it
//! before the fire itself goes out. Integer state, ticked with the map; placed deterministically in
//! groves (`scatter`).

use crate::balance::Trees;
use crate::map::Lcg;
use crate::path::Mobility;
use crate::terrain::Heightmap;
use crate::time::{Countdown, Every, Tick, Ticks};
use pop3_format::WORLD_UNITS_PER_CELL;

/// A full tree's size, unless the player's `constant.dat` says otherwise (`balance::Trees`).
pub const MAX_SIZE: u8 = 4;
/// A tree regains `TREE<N>_WOOD_GROW` (file 2, `balance::Trees`) every 16 turns (rev/economy.md "Regrowth").
const GROW_EVERY: Every = Every::new(16);
pub const WOOD_GROW: u16 = 2;
/// Wood in one size: `TREE<N>_WOOD_VALUE` 400 over `MAX_SIZE` pieces, a load of `WOOD_BRAVE` 100.
pub const WOOD_PER_SIZE: u16 = 100;
/// To grow one size: 800 turns.
pub const GROW_TICKS: Ticks =
    Ticks::new(WOOD_PER_SIZE as u32 / WOOD_GROW as u32 * GROW_EVERY.period());
/// Tree types: 0-5 are the levels' scenery trees (models 1-6), 6-17 the other original tree objects
/// (`pop3_format::catalog::tree_object`); the client maps a variant to a model.
pub const VARIANTS: u8 = pop3_format::catalog::TREE_TYPES;
/// How long a tree burns, traced exactly: the SAME fixed length as its companion flame
/// (`burning_trees::VISUAL_TICKS` [client]), set directly by its own ignite trigger, not derived from its size
/// (rev/fire.md "Ground fire, ignited trees, and a burning building's flame").
pub const BURN_TICKS: Ticks = Ticks::new(76);
/// Wood stock drained a turn while it burns (same section): continuously shrinks `size` towards 0 well before
/// `BURN_TICKS` ends for anything short of a full tree, matching the original's "crosses its own delete-floor
/// partway through the clock" rather than at its very end.
const BURN_DRAIN: u16 = 4;
/// No tree this close (cells) to a reincarnation site: its stones and spawn ground stay clear.
pub const SITE_CLEARANCE: i32 = 7;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Tree {
    /// World units, at a cell centre.
    pub x: u16,
    pub z: u16,
    pub variant: u8,
    pub size: u8,
    /// Turn about the vertical axis, 2048ths (the level's scenery angle, else scattered by position).
    pub angle: u16,
    growth: u16,
    /// Its fire, while it burns.
    pub burning: Option<Countdown>,
    /// Wood stock left while it burns (`WOOD_PER_SIZE` units), draining by `BURN_DRAIN` a turn; `size` tracks it.
    burn_stock: u16,
}

impl Tree {
    pub fn new((cx, cz): (i32, i32), variant: u8, size: u8) -> Self {
        let centre = |c: i32| {
            (c.rem_euclid(128) as u32 * WORLD_UNITS_PER_CELL + WORLD_UNITS_PER_CELL / 2) as u16
        };
        let (x, z) = (centre(cx), centre(cz));
        Tree {
            x,
            z,
            variant: variant % VARIANTS,
            size,
            angle: scattered_angle(x, z),
            growth: 0,
            burning: None,
            burn_stock: 0,
        }
    }

    pub fn with_angle(self, angle: u16) -> Self {
        Tree {
            angle: angle % pop3_format::level::FULL_TURN,
            ..self
        }
    }

    pub fn cell(&self) -> (i32, i32) {
        (
            (self.x as u32 / WORLD_UNITS_PER_CELL) as i32,
            (self.z as u32 / WORLD_UNITS_PER_CELL) as i32,
        )
    }

    pub fn is_visible(&self) -> bool {
        self.size > 0
    }

    /// The pieces of wood it can give now: none while it burns.
    pub fn wood(&self) -> u8 {
        if self.burning.is_some() { 0 } else { self.size }
    }

    /// Its own fraction of `MAX_SIZE` to draw it at right now, in units of `size` but not itself a
    /// whole number: while it burns, `burn_stock` continuously (so the model shrinks smoothly as it
    /// drains, `BURN_DRAIN` a turn, rather than jumping once per whole piece the way reading `size`
    /// itself for this would); otherwise plain `size`, already a whole number (regrowth is gradual too,
    /// `growth`, but only `size` itself ever changes what is drawn - not reported as a problem, left
    /// alone). `[ours]`: the original's own drawn size while a tree burns is not traced, only that
    /// `size` is a gameplay unit (whole pieces of wood), not necessarily how it looks.
    pub fn visual_size(&self) -> f32 {
        match self.burning {
            Some(_) => self.burn_stock as f32 / WOOD_PER_SIZE as f32,
            None => self.size as f32,
        }
    }

    /// Sets it on fire; false when there is nothing to burn (size 0) or it already burns.
    pub fn ignite(&mut self) -> bool {
        if self.size == 0 || self.burning.is_some() {
            return false;
        }
        self.burning = Some(Countdown::new(BURN_TICKS));
        self.burn_stock = self.size as u16 * WOOD_PER_SIZE;
        true
    }

    /// The tick its fire was lit, the map being at `now`; None when it does not burn.
    pub fn lit_at(&self, now: Tick) -> Option<Tick> {
        self.burning
            .map(|c| Tick::from_wire(now.to_wire().wrapping_sub(c.done().get())))
    }

    /// One turn: its fire burns on, burning it to nothing when out; else, if its cell has become open sea (a land
    /// bridge, flatten, erosion, earthquake...), it drops to size 0 at once and stays dormant, like a burnt one -
    /// `[ours]`, reported but not traced; else on the original's growth turns, `grow`.
    pub fn tick(&mut self, now: Tick, submerged: bool, balance: &Trees) {
        if let Some(fire) = self.burning.as_mut() {
            self.burn_stock = self.burn_stock.saturating_sub(BURN_DRAIN);
            self.size = if self.burn_stock <= WOOD_PER_SIZE {
                0
            } else {
                (self.burn_stock / WOOD_PER_SIZE) as u8
            };
            if fire.tick() {
                (self.burning, self.size, self.growth, self.burn_stock) = (None, 0, 0, 0);
            }
        } else if submerged {
            (self.size, self.growth) = (0, 0);
        } else if GROW_EVERY.fires(now, 0) {
            self.grow(balance.full(self.variant), balance.grow(self.variant));
        }
    }

    /// Below its `full` size: regains `wood`, one size per `WOOD_PER_SIZE`.
    fn grow(&mut self, full: u8, wood: u16) {
        if self.size >= full {
            self.growth = 0;
            return;
        }
        self.growth += wood;
        if self.growth >= WOOD_PER_SIZE {
            self.growth -= WOOD_PER_SIZE;
            self.size += 1;
        }
    }

    /// Takes one piece of wood: false if it has none to give (`wood`).
    pub fn cut(&mut self) -> bool {
        if self.wood() == 0 {
            return false;
        }
        self.size -= 1;
        true
    }
}

/// A fixed turn per position (2048ths) for trees without one, the same every run.
pub fn scattered_angle(x: u16, z: u16) -> u16 {
    let h = (x as u32).wrapping_mul(2_654_435_761) ^ (z as u32).wrapping_mul(40_503);
    (h % pop3_format::level::FULL_TURN as u32) as u16
}

/// Groves of trees on ground units can walk, clear of `sites` (cells), at most one tree per cell:
/// `groves` centres picked at random, each with 3-8 trees within 3 cells. Same seed, same trees.
pub fn scatter(terrain: &Heightmap, seed: u32, sites: &[(i32, i32)], groves: usize) -> Vec<Tree> {
    let size = terrain.size() as i32;
    let mut rng = Lcg(seed.max(1));
    let torus = |a: i32, b: i32| {
        let d = (a - b).rem_euclid(size);
        d.min(size - d)
    };
    let clear = |c: (i32, i32)| {
        sites
            .iter()
            .all(|s| torus(c.0, s.0).max(torus(c.1, s.1)) > SITE_CLEARANCE)
    };
    let mut trees: Vec<Tree> = Vec::new();
    for _ in 0..groves {
        let centre = (
            (rng.next_u32() % size as u32) as i32,
            (rng.next_u32() % size as u32) as i32,
        );
        let count = 3 + rng.next_u32() % 6;
        for _ in 0..count {
            let cell = (
                centre.0 + (rng.next_u32() % 7) as i32 - 3,
                centre.1 + (rng.next_u32() % 7) as i32 - 3,
            );
            let cell = (cell.0.rem_euclid(size), cell.1.rem_euclid(size));
            let (variant, tree_size) = (
                (rng.next_u32() % VARIANTS as u32) as u8,
                1 + (rng.next_u32() % MAX_SIZE as u32) as u8,
            );
            if Mobility::Walk.passable(terrain, cell)
                && clear(cell)
                && trees.iter().all(|t| t.cell() != cell)
            {
                trees.push(Tree::new(cell, variant, tree_size));
            }
        }
    }
    trees
}

/// The cell a tree planted at world point `p` takes (same corner-cell mapping as `campfire::cell_at`).
pub fn cell_at((x, z): (u16, u16)) -> (i32, i32) {
    (crate::unit::cell_of(x), crate::unit::cell_of(z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit::is_sea;

    fn island() -> Heightmap {
        let mut t = Heightmap::new(128);
        for z in 20..100 {
            for x in 20..100 {
                t.set(x, z, 100);
            }
        }
        t
    }

    #[test]
    fn angle_from_the_level_or_scattered() {
        let t = Tree::new((5, 5), 0, 4);
        assert_eq!(
            t.angle,
            Tree::new((5, 5), 1, 2).angle,
            "same cell, same turn"
        );
        assert_ne!(t.angle, Tree::new((6, 5), 0, 4).angle);
        assert!(t.angle < 2048);
        assert_eq!(t.with_angle(2048 + 512).angle, 512);
    }

    fn run(t: &mut Tree, turns: std::ops::RangeInclusive<u32>) {
        for n in turns {
            t.tick(Tick::from_wire(n), false, &Trees::default());
        }
    }

    #[test]
    fn grows_one_size_on_the_800th_turn_up_to_four() {
        assert_eq!(GROW_TICKS, Ticks::new(800));
        let mut t = Tree::new((5, 5), 3, 0);
        assert!(!t.is_visible());
        run(&mut t, 1..=799);
        assert_eq!(t.size, 0);
        run(&mut t, 800..=800);
        assert_eq!(t.size, 1);
        run(&mut t, 801..=3200);
        assert_eq!(t.size, MAX_SIZE);
        run(&mut t, 3201..=6400);
        assert_eq!((t.size, t.growth), (MAX_SIZE, 0));
    }

    #[test]
    fn a_file_s_own_numbers_decide_how_far_and_how_fast_it_grows() {
        let file = b"P3CONST_TREE1_WOOD_VALUE = 200\nP3CONST_TREE1_WOOD_GROW = 50\n";
        let mut balance = crate::balance::Balance::ours();
        balance.apply_constants(&pop3_format::Constants::parse(file).unwrap());
        let mut t = Tree::new((5, 5), 0, 0);
        let mut run = |turns: std::ops::RangeInclusive<u32>| {
            turns.for_each(|n| t.tick(Tick::from_wire(n), false, &balance.trees));
            t.size
        };
        assert_eq!([run(1..=31), run(32..=64), run(65..=800)], [0, 2, 2]);
    }

    #[test]
    fn cell_at_matches_the_cell_a_tree_there_would_report() {
        let p = (
            3 * pop3_format::WORLD_UNITS_PER_CELL as u16 + 9,
            70 * pop3_format::WORLD_UNITS_PER_CELL as u16,
        );
        assert_eq!(cell_at(p), (3, 70));
        assert_eq!(Tree::new(cell_at(p), 0, MAX_SIZE).cell(), (3, 70));
    }

    #[test]
    fn grows_only_on_the_original_turns() {
        let mut t = Tree::new((5, 5), 0, 0);
        run(&mut t, 1..=15);
        assert_eq!(t.growth, 0);
        run(&mut t, 16..=16);
        assert_eq!(t.growth, WOOD_GROW);
        run(&mut t, 17..=31);
        assert_eq!(t.growth, WOOD_GROW);
        run(&mut t, 32..=32);
        assert_eq!(t.growth, 2 * WOOD_GROW);
    }

    #[test]
    fn a_submerged_tree_drops_to_size_0_at_once_and_does_not_regrow_while_wet() {
        let mut t = Tree::new((5, 5), 0, MAX_SIZE);
        t.tick(Tick::from_wire(1), true, &Trees::default());
        assert_eq!(
            (t.size, t.growth, t.cell()),
            (0, 0, (5, 5)),
            "dormant at once, same spot"
        );
        for n in 2..=800 {
            t.tick(Tick::from_wire(n), true, &Trees::default());
        }
        assert_eq!(
            t.size, 0,
            "would have grown back by now if it weren't still wet"
        );
        run(&mut t, 801..=2600);
        assert!(t.size >= 1, "grows normally again once dry");
    }

    #[test]
    fn cutting_takes_one_piece_and_keeps_the_growth() {
        let mut t = Tree::new((5, 5), 0, 2);
        run(&mut t, 1..=400);
        assert!(t.cut());
        assert_eq!((t.size, t.growth), (1, 50));
        run(&mut t, 401..=800);
        assert_eq!(t.size, 2, "half a size was already there");
        assert!(t.cut() && t.cut());
        assert!(!t.cut(), "nothing left");
        assert_eq!((t.size, t.cell()), (0, (5, 5)), "stays in place, invisible");
    }

    #[test]
    fn a_burning_tree_gives_no_wood_and_its_size_drains_before_the_fire_goes_out() {
        let mut t = Tree::new((5, 5), 0, 3);
        assert!(t.ignite());
        assert!(!t.ignite(), "already burning");
        assert!(!t.cut() && t.wood() == 0);
        run(&mut t, 1..=1);
        assert_eq!(t.size, 2, "starts shrinking right away");
        run(&mut t, 2..=49);
        assert_eq!(t.size, 1, "still shrinking");
        run(&mut t, 50..=50);
        assert_eq!(
            (t.size, t.burning.is_some()),
            (0, true),
            "gone well before its own fire ends"
        );
        assert_eq!(
            t.lit_at(Tick::from_wire(500)),
            Some(Tick::from_wire(500 - 50))
        );
        run(&mut t, 51..=BURN_TICKS.get() - 1);
        assert_eq!(
            (t.size, t.burning.is_some()),
            (0, true),
            "flame still out until the fixed length ends"
        );
        run(&mut t, BURN_TICKS.get()..=BURN_TICKS.get());
        assert_eq!((t.size, t.burning), (0, None), "burnt");
        assert!(!t.ignite(), "nothing left to burn");
        run(&mut t, 1..=GROW_TICKS.get());
        assert_eq!(t.size, 1, "grows back");
    }

    #[test]
    fn visual_size_shrinks_every_tick_while_a_whole_tree_s_size_jumps_at_once_then_holds() {
        let mut t = Tree::new((5, 5), 0, 3);
        assert_eq!(
            t.visual_size(),
            3.0,
            "matches size before it ever catches fire"
        );
        assert!(t.ignite());
        let sizes: Vec<f32> = (1..=10u32)
            .map(|k| {
                run(&mut t, k..=k);
                t.visual_size()
            })
            .collect();
        assert!(
            sizes.windows(2).all(|w| w[1] < w[0]),
            "strictly shrinks every single tick: {sizes:?}"
        );
        assert_eq!(
            t.size, 2,
            "meanwhile the whole-piece size jumped once (tick 1) then holds for many turns - the bug this fixes, read directly for the draw scale instead"
        );
    }

    #[test]
    fn scatter_is_deterministic_on_land_and_clear_of_sites() {
        let t = island();
        let site = (60, 60);
        let trees = scatter(&t, 7, &[site], 40);
        assert_eq!(trees, scatter(&t, 7, &[site], 40));
        assert_ne!(trees, scatter(&t, 8, &[site], 40));
        assert!(trees.len() > 20, "{} trees", trees.len());
        for tree in &trees {
            let c = tree.cell();
            assert!(!is_sea(&t, c));
            assert!((c.0 - site.0).abs().max((c.1 - site.1).abs()) > SITE_CLEARANCE);
            assert!((1..=MAX_SIZE).contains(&tree.size) && tree.variant < VARIANTS);
        }
        let mut cells: Vec<_> = trees.iter().map(Tree::cell).collect();
        cells.sort();
        cells.dedup();
        assert_eq!(cells.len(), trees.len(), "one tree per cell");
    }
}
