//! Furnace smelting: the authoritative 1.12.2 smelting map.

/// One smelting rule: input (id, meta; 32767 = any meta) → output + xp.
#[derive(Debug, Clone, Copy)]
pub struct SmeltingEntry {
    pub in_id: u16,
    pub in_meta: u16,
    pub out_id: u16,
    pub out_meta: u16,
    pub out_count: u8,
    pub experience: f32,
}

/// The result of smelting one input item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmeltResult {
    pub stack: crate::crafting::ItemStack,
    pub experience: f32,
}

/// Parses `vanilla_smelting.csv` (columns: in_id,in_meta,out_id,out_meta,
/// out_count,experience).
pub fn parse(csv: &str) -> Vec<SmeltingEntry> {
    csv.lines()
        .skip(1) // header
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let mut c = line.split(',');
            let num =
                |i: usize| -> u16 { c.clone().nth(i).and_then(|v| v.parse().ok()).unwrap_or(0) };
            SmeltingEntry {
                in_id: num(0),
                in_meta: num(1),
                out_id: num(2),
                out_meta: num(3),
                out_count: num(4) as u8,
                experience: c.nth(5).and_then(|v| v.parse().ok()).unwrap_or(0.0),
            }
        })
        .collect()
}

/// Vanilla `FurnaceRecipes.getSmeltingResult`: first rule accepting the item.
pub fn smelt(db: &[SmeltingEntry], id: u16, meta: u16) -> Option<SmeltResult> {
    let e = db.iter().find(|e| {
        e.in_id == id && (e.in_meta == crate::crafting::META_WILDCARD || e.in_meta == meta)
    })?;
    Some(SmeltResult {
        stack: crate::crafting::ItemStack::new(e.out_id, e.out_meta, e.out_count),
        experience: e.experience,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_count_and_wildcards() {
        let db = parse(crate::crafting::vanilla_recipes::SMELTING_CSV);
        assert_eq!(db.len(), 67);
        // Fish recipe accepts any meta (wildcard 32767).
        assert!(db
            .iter()
            .any(|e| e.in_meta == crate::crafting::META_WILDCARD));
    }

    #[test]
    fn smelt_values_from_vanilla() {
        let db = parse(crate::crafting::vanilla_recipes::SMELTING_CSV);
        // Iron ore -> iron ingot.
        let r = smelt(&db, 15, 0).unwrap();
        assert_eq!(r.stack.id, 265);
        assert!((r.experience - 0.7).abs() < 1e-4, "iron ore xp is 0.7");
    }
}
