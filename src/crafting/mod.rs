//! Crafting and smelting, with the authoritative 1.12.2 recipe database.
//!
//! The database is the dump from the real jar (`study/README.md`): 432
//! Shaped/Shapeless recipes and 67 furnace recipes, embedded as CSV and
//! parsed once at startup. The 11 "special" 1.12.2 recipes (fireworks,
//! armor dyes, map cloning, tipped arrows, ...) are not in the
//! dump and remain unimplemented.
//!
//! Matching follows vanilla semantics:
//! * shaped: recipe window may sit anywhere in the grid, mirrored variant
//!   also tried, and cells outside the window must be empty;
//! * ingredient meta 32767 (vanilla wildcard) accepts any damage;
//! * shapeless: order-independent multiset match, counts ignored.

pub mod furnace;
pub mod vanilla_recipes;

use std::sync::OnceLock;

/// A stack of items: id, damage/metadata, count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemStack {
    pub id: u16,
    pub meta: u16,
    pub count: u8,
}

impl ItemStack {
    pub const fn new(id: u16, meta: u16, count: u8) -> Self {
        ItemStack { id, meta, count }
    }
}

/// Vanilla's wildcard metadata (OreDictionary.WILDCARD_VALUE).
pub const META_WILDCARD: u16 = 32767;

/// One crafting ingredient: the accepted (id, meta) pairs (single pair for
/// exact stacks, several for `w:` multi-accept ingredients like "any plank").
#[derive(Debug, Clone)]
pub struct Ingredient {
    pub accepted: Vec<(u16, u16)>,
    pub count: u8,
}

impl Ingredient {
    /// Does this ingredient accept `s`? (vanilla `Ingredient.apply`)
    pub fn accepts(&self, s: &ItemStack) -> bool {
        self.accepted
            .iter()
            .any(|&(id, meta)| id == s.id && (meta == META_WILDCARD || meta == s.meta))
    }

    fn parse(spec: &str) -> Ingredient {
        if spec.is_empty() {
            return Ingredient {
                accepted: Vec::new(),
                count: 0,
            };
        }
        let rest = spec.strip_prefix("w:").unwrap_or(spec);
        let parse_one = |v: &str| -> (u16, u16) {
            let mut it = v.split('/');
            let id = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            let meta = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            (id, meta)
        };
        // Accepted stacks are '|'-joined; all share the same count.
        let mut accepted: Vec<(u16, u16)> = Vec::new();
        let mut count = 0;
        for part in rest.split('|').filter(|v| !v.is_empty()) {
            accepted.push(parse_one(part));
            if count == 0 {
                count = part
                    .split('/')
                    .nth(2)
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(1);
            }
        }
        Ingredient { accepted, count }
    }
}

#[derive(Debug, Clone)]
pub struct ShapedRecipe {
    pub name: &'static str,
    pub width: usize,
    pub height: usize,
    /// Row-major cells; `None` = empty slot.
    pub cells: Vec<Option<Ingredient>>,
    pub output: ItemStack,
}

#[derive(Debug, Clone)]
pub struct ShapelessRecipe {
    pub name: &'static str,
    pub ingredients: Vec<Ingredient>,
    pub output: ItemStack,
}

#[derive(Debug, Clone)]
pub enum Recipe {
    Shaped(ShapedRecipe),
    Shapeless(ShapelessRecipe),
}

impl Recipe {
    pub fn output(&self) -> &ItemStack {
        match self {
            Recipe::Shaped(r) => &r.output,
            Recipe::Shapeless(r) => &r.output,
        }
    }
}

impl ShapedRecipe {
    /// Vanilla `ShapedRecipes.matches`: try every offset, normal + mirrored,
    /// cells outside the window must be empty.
    fn matches(
        &self,
        grid: &[Option<ItemStack>],
        grid_w: usize,
        grid_h: usize,
        mirrored: bool,
    ) -> bool {
        if self.width > grid_w || self.height > grid_h {
            return false;
        }
        for off_y in 0..=(grid_h - self.height) {
            for off_x in 0..=(grid_w - self.width) {
                if self.matches_at(grid, grid_w, off_x, off_y, mirrored) {
                    return true;
                }
            }
        }
        false
    }

    fn matches_at(
        &self,
        grid: &[Option<ItemStack>],
        grid_w: usize,
        off_x: usize,
        off_y: usize,
        mirrored: bool,
    ) -> bool {
        let grid_h = grid.len() / grid_w;
        // Vanilla: every grid cell must either match its window ingredient
        // or, outside the window, be empty.
        for gy in 0..grid_h {
            for gx in 0..grid_w {
                let stack = grid[gy * grid_w + gx].as_ref();
                let in_window = gx >= off_x
                    && gx < off_x + self.width
                    && gy >= off_y
                    && gy < off_y + self.height;
                if !in_window {
                    if stack.is_some() {
                        return false;
                    }
                    continue;
                }
                let cx = gx - off_x;
                let cy = gy - off_y;
                let rx = if mirrored { self.width - 1 - cx } else { cx };
                let cell = &self.cells[cy * self.width + rx];
                match (cell, stack) {
                    (None, None) => {}
                    (Some(ing), Some(s)) if ing.accepts(s) => {}
                    _ => return false,
                }
            }
        }
        true
    }
}

impl ShapelessRecipe {
    /// Vanilla `ShapelessRecipes.matches`: order-independent, counts ignored.
    fn matches(&self, grid: &[Option<ItemStack>]) -> bool {
        let mut remaining: Vec<&ItemStack> = grid.iter().flatten().collect();
        if remaining.len() != self.ingredients.len() {
            return false;
        }
        for ing in &self.ingredients {
            let pos = remaining.iter().position(|s| ing.accepts(s));
            match pos {
                Some(i) => {
                    remaining.swap_remove(i);
                }
                None => return false,
            }
        }
        true
    }
}

/// The parsed recipe database plus lookup (vanilla `CraftingManager`).
pub struct CraftingDb {
    pub recipes: Vec<Recipe>,
    smelting: Vec<furnace::SmeltingEntry>,
}

/// Static parsed database (parsed from the embedded dumps once).
pub fn db() -> &'static CraftingDb {
    static DB: OnceLock<CraftingDb> = OnceLock::new();
    DB.get_or_init(|| {
        let recipes = vanilla_recipes::parse(vanilla_recipes::CSV);
        let smelting = furnace::parse(vanilla_recipes::SMELTING_CSV);
        CraftingDb { recipes, smelting }
    })
}

impl CraftingDb {
    /// Vanilla `CraftingManager.findMatchingRecipe`: first recipe that
    /// matches the grid, in registration order.
    pub fn find_match(&self, grid: &[Option<ItemStack>], grid_w: usize) -> Option<ItemStack> {
        let grid_h = grid.len() / grid_w;
        let empty = grid.iter().all(|s| s.is_none());
        if empty {
            return None;
        }
        for recipe in &self.recipes {
            match recipe {
                Recipe::Shaped(r) => {
                    if r.matches(grid, grid_w, grid_h, false)
                        || r.matches(grid, grid_w, grid_h, true)
                    {
                        return Some(r.output);
                    }
                }
                Recipe::Shapeless(r) => {
                    if r.matches(grid) {
                        return Some(r.output);
                    }
                }
            }
        }
        None
    }

    /// Furnace smelting (vanilla `FurnaceRecipes.smelt`).
    pub fn smelt(&self, id: u16, meta: u16) -> Option<furnace::SmeltResult> {
        furnace::smelt(&self.smelting, id, meta)
    }

    pub fn recipe_count(&self) -> usize {
        self.recipes.len()
    }

    pub fn smelting_count(&self) -> usize {
        self.smelting.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid3(cells: &[(usize, ItemStack)]) -> Vec<Option<ItemStack>> {
        let mut g = vec![None; 9];
        for &(i, s) in cells {
            g[i] = Some(s);
        }
        g
    }

    #[allow(dead_code)]
    fn item(id: u16) -> Option<ItemStack> {
        Some(ItemStack::new(id, 0, 1))
    }

    #[test]
    fn database_loaded() {
        let db = db();
        assert_eq!(db.recipe_count(), 432, "all dumpable 1.12.2 recipes");
        assert_eq!(db.smelting_count(), 67);
    }

    #[test]
    fn sticks_from_planks() {
        let db = db();
        let plank = ItemStack::new(5, 0, 1);
        // 2 planks stacked vertically in a 2x2 grid -> 4 sticks (horizontal
        // placement would be a pressure plate — vanilla first-match order).
        let g = vec![Some(plank), None, Some(plank), None];
        let out = db.find_match(&g, 2).expect("stick recipe");
        assert_eq!((out.id, out.count), (280, 4));
    }

    #[test]
    fn any_plank_variant_makes_sticks() {
        let db = db();
        // Birch planks are meta 2: the wildcard "any plank" ingredient must
        // accept them. Vertical placement (sticks), not horizontal (plate).
        let birch = ItemStack::new(5, 2, 1);
        let g = vec![Some(birch), None, Some(birch), None];
        let out = db.find_match(&g, 2).expect("wildcard plank recipe");
        assert_eq!(out.id, 280);
    }

    #[test]
    fn horizontal_planks_make_pressure_plate() {
        let db = db();
        // Vanilla: 2 planks side by side is a pressure plate, not sticks.
        let plank = ItemStack::new(5, 0, 1);
        let g = vec![Some(plank), Some(plank), None, None];
        let out = db.find_match(&g, 2).expect("pressure plate");
        assert_eq!(out.id, 72);
    }

    #[test]
    fn crafting_table_four_planks() {
        let db = db();
        let plank = ItemStack::new(5, 0, 1);
        let g = vec![Some(plank), Some(plank), Some(plank), Some(plank)];
        let out = db.find_match(&g, 2).expect("table recipe");
        assert_eq!((out.id, out.count), (58, 1));
    }

    #[test]
    fn torch_coal_over_stick() {
        let db = db();
        let coal = ItemStack::new(263, 0, 1);
        let stick = ItemStack::new(280, 0, 1);
        // Vertical: coal above stick (cells 0 and 2). Horizontal is not a
        // torch (differentially verified against the jar).
        let g = vec![Some(coal), None, Some(stick), None];
        let out = db.find_match(&g, 2).expect("torch recipe");
        assert_eq!((out.id, out.count), (50, 4));
    }

    #[test]
    fn chest_ring_in_3x3() {
        let db = db();
        let plank = ItemStack::new(5, 0, 1);
        let mut g = vec![Some(plank); 9];
        g[4] = None; // center empty
        let out = db.find_match(&g, 3).expect("chest recipe");
        assert_eq!((out.id, out.count), (54, 1));
    }

    #[test]
    fn shaped_offset_in_3x3() {
        let db = db();
        // Sticks recipe centered in a 3x3 grid (vanilla allows offsets).
        let plank = ItemStack::new(5, 0, 1);
        let g = grid3(&[(1, plank), (4, plank)]);
        let out = db.find_match(&g, 3).expect("offset stick recipe");
        assert_eq!(out.id, 280);
    }

    #[test]
    fn outside_cells_must_be_empty() {
        let db = db();
        // Stick recipe + a stray plank outside the window: no match.
        let plank = ItemStack::new(5, 0, 1);
        let g = grid3(&[(0, plank), (3, plank), (1, plank)]);
        assert!(db.find_match(&g, 3).is_none());
    }

    #[test]
    fn door_shape_two_by_three() {
        let db = db();
        // 2x3 column of acacia planks (meta 4) is a DOOR (3 of them), not
        // stairs — vanilla registration order resolves the ambiguity.
        let acacia = ItemStack::new(5, 4, 1);
        let g = grid3(&[
            (0, acacia),
            (1, acacia),
            (3, acacia),
            (4, acacia),
            (6, acacia),
            (7, acacia),
        ]);
        let out = db.find_match(&g, 3).expect("acacia door");
        assert_eq!((out.id, out.meta, out.count), (430, 0, 3));
    }

    #[test]
    fn stairs_use_exact_plank_meta() {
        let db = db();
        // The registered stair shape (jar-verified): left-leaning stairs
        // [P _ _ / P P _ / P P P]. Acacia planks are meta 4.
        let acacia = ItemStack::new(5, 4, 1);
        let g = grid3(&[
            (0, acacia),
            (3, acacia),
            (4, acacia),
            (6, acacia),
            (7, acacia),
            (8, acacia),
        ]);
        let out = db.find_match(&g, 3).expect("acacia stairs");
        assert_eq!((out.id, out.meta, out.count), (163, 0, 4));
        // Oak planks in the same shape give OAK stairs (id 53), not acacia.
        let oak = ItemStack::new(5, 0, 1);
        let g = grid3(&[(0, oak), (3, oak), (4, oak), (6, oak), (7, oak), (8, oak)]);
        let out = db.find_match(&g, 3).expect("oak stairs");
        assert_eq!(out.id, 53);
        // The 180°-rotated shape is NOT a stair in vanilla 1.12.2 (differentially verified).
        let g = grid3(&[
            (0, acacia),
            (1, acacia),
            (2, acacia),
            (3, acacia),
            (4, acacia),
            (8, acacia),
        ]);
        assert!(db.find_match(&g, 3).is_none());
    }

    #[test]
    fn mirrored_shaped_matches() {
        let db = db();
        // Iron axe is asymmetric: [Fe Fe / Fe St / _ St].
        let iron = ItemStack::new(265, 0, 1);
        let stick = ItemStack::new(280, 0, 1);
        let g = grid3(&[(0, iron), (1, iron), (3, iron), (4, stick), (7, stick)]);
        let out = db.find_match(&g, 3).expect("iron axe");
        assert_eq!(out.id, 258);
        // Mirror (vanilla tries the flipped variant): [Fe Fe / St Fe / St _].
        // Shape confirmed differentially against the real jar.
        let g = grid3(&[(0, iron), (1, iron), (3, stick), (4, iron), (6, stick)]);
        let out = db.find_match(&g, 3).expect("mirrored iron axe");
        assert_eq!(out.id, 258);
    }

    #[test]
    fn differential_corpus_matches_vanilla_jar() {
        // Every vector's expected output was captured from the REAL 1.12.2
        // jar via study/DifferentialCrafting.java (vanilla's own
        // CraftingManager). If this fails, our crafting diverges from vanilla.
        let corpus = include_str!("../../study/crafting_vectors.csv");
        let db = db();
        let mut cases = 0;
        for line in corpus.lines() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let (grid_part, expected) = line.rsplit_once('|').expect("corpus line format");
            let parts: Vec<&str> = grid_part.split('|').collect();
            let w: usize = parts[0].parse().expect("grid width");
            let h: usize = parts[1].parse().expect("grid height");
            let cells: Vec<Option<ItemStack>> = parts[2..]
                .iter()
                .map(|c| {
                    if c.is_empty() {
                        None
                    } else {
                        let mut it = c.split('/');
                        let id = it.next().unwrap().parse().unwrap();
                        let meta = it.next().unwrap().parse().unwrap();
                        let count = it.next().unwrap().parse().unwrap();
                        Some(ItemStack::new(id, meta, count))
                    }
                })
                .collect();
            // The vanilla probe reads the first w*h cells and ignores extras.
            let cells = &cells[..(w * h).min(cells.len())];
            let got = db.find_match(cells, w);
            let got_str = match got {
                Some(s) => format!("{}/{}/{}", s.id, s.meta, s.count),
                None => "none".to_string(),
            };
            assert_eq!(got_str, expected, "differential crafting case: {line}");
            cases += 1;
        }
        assert!(cases >= 18, "corpus should cover 18+ cases, got {cases}");
    }

    #[test]
    fn furnace_smelting() {
        let db = db();
        // Iron ore -> iron ingot, any meta.
        let r = db.smelt(15, 0).expect("iron ore smelts");
        assert_eq!((r.stack.id, r.stack.count), (265, 1));
        // Sand (any meta) -> glass.
        let r = db.smelt(12, 1).expect("sand smelts");
        assert_eq!(r.stack.id, 20);
        // Cobblestone -> stone.
        let r = db.smelt(4, 0).expect("cobble smelts");
        assert_eq!(r.stack.id, 1);
        // A non-smeltable item returns None.
        assert!(db.smelt(280, 0).is_none(), "sticks don't smelt");
    }
}
