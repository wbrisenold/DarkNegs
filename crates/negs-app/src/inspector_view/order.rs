//! The inspector's saved arrangement: the tabs' order and, per tab, the
//! sections' (`InspectorOrder` in `Inspector.swift`, keys `inspectorTabOrder`
//! and `inspectorBlockOrder`). Settings › Look writes it; a view reads it as
//! it lays out. Stored as `light,colour,…` and `light:Tone,Camera|film:…`.
//!
//! Unknown names are dropped and missing ones follow in schema order, so an
//! upgraded build never hides a section a settings file never heard of.

use crate::edits::Tab;

use super::schema::{Kind, Row, RowId};

/// The stored tab order: known names in their stored order, then the rest.
pub fn tabs(stored: &str) -> Vec<Tab> {
    let mut order: Vec<Tab> = Vec::new();
    for name in stored.split(',') {
        let tab = Tab::ALL.into_iter().find(|t| t.title().eq_ignore_ascii_case(name.trim()));
        if let Some(tab) = tab
            && !order.contains(&tab)
        {
            order.push(tab);
        }
    }
    let missing: Vec<Tab> = Tab::ALL.into_iter().filter(|t| !order.contains(t)).collect();
    order.extend(missing);
    order
}

/// `tab`'s section titles, in the order the schema built them.
pub fn sections(schema: &[Row], tab: Tab) -> Vec<&'static str> {
    schema
        .iter()
        .filter(|row| row.tab == tab)
        .filter_map(|row| match row.kind {
            Kind::Section(title) => Some(title),
            _ => None,
        })
        .collect()
}

/// `tab`'s sections in their stored order, then any the file doesn't name.
pub fn blocks(stored: &str, tab: Tab, schema: &[Row]) -> Vec<&'static str> {
    let known = sections(schema, tab);
    let mut order: Vec<&'static str> = Vec::new();
    for (name, titles) in entries(stored) {
        if !name.eq_ignore_ascii_case(tab.title()) {
            continue;
        }
        for title in titles {
            if let Some(found) = known.iter().copied().find(|k| k.eq_ignore_ascii_case(&title))
                && !order.contains(&found)
            {
                order.push(found);
            }
        }
    }
    let missing: Vec<&'static str> = known.into_iter().filter(|k| !order.contains(k)).collect();
    order.extend(missing);
    order
}

/// `stored` with `tab`'s sections replaced by `order`; other tabs stay.
pub fn storing(order: &[&str], tab: Tab, stored: &str) -> String {
    let mut kept: Vec<String> = entries(stored)
        .filter(|(name, _)| !name.eq_ignore_ascii_case(tab.title()))
        .map(|(name, titles)| format!("{name}:{}", titles.join(",")))
        .collect();
    kept.push(format!("{}:{}", tab.title(), order.join(",")));
    kept.join("|")
}

/// The tab override for one named adjustment panel, or its schema tab.
pub fn panel_tab(stored: &str, title: &str, default: Tab) -> Tab {
    stored
        .split('|')
        .filter_map(|entry| entry.split_once('='))
        .find(|(name, _)| name.eq_ignore_ascii_case(title))
        .and_then(|(_, tab)| Tab::ALL.into_iter().find(|candidate| candidate.title().eq_ignore_ascii_case(tab)))
        .unwrap_or(default)
}

/// Replaces one panel's destination. Default placements stay implicit.
pub fn storing_panel_tab(stored: &str, title: &str, tab: Tab, default: Tab) -> String {
    let mut entries: Vec<String> = stored
        .split('|')
        .filter_map(|entry| entry.split_once('='))
        .filter(|(name, _)| !name.eq_ignore_ascii_case(title))
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    if tab != default {
        entries.push(format!("{title}={}", tab.title()));
    }
    entries.join("|")
}

/// Row ids in the order they draw: `schema`, with `tab`'s sections in their
/// stored order and every other row where it was. Ids stay schema ids, so a
/// row's commands never move.
pub fn arrange(schema: &[Row], stored: &str, tab: Tab) -> Vec<RowId> {
    let mut order: Vec<RowId> = (0..schema.len()).collect();
    let rows: Vec<RowId> = order.iter().copied().filter(|i| schema[*i].tab == tab).collect();
    if rows.is_empty() {
        return order;
    }
    // A block is a section's own rows; rows before the first section stand
    // as the tab's leading block, titled empty.
    let mut blocks: Vec<(&'static str, Vec<RowId>)> = Vec::new();
    for id in &rows {
        match schema[*id].kind {
            Kind::Section(title) => blocks.push((title, vec![*id])),
            _ => match blocks.last_mut() {
                Some(last) => last.1.push(*id),
                None => blocks.push(("", vec![*id])),
            },
        }
    }
    let wanted = blocks_order(stored, tab, &blocks.iter().map(|(title, _)| *title).collect::<Vec<_>>());
    let mut reordered: Vec<RowId> = Vec::with_capacity(rows.len());
    for index in wanted {
        reordered.extend(blocks[index].1.iter().copied());
    }
    // `rows` is ascending, so each tab row takes an earlier row's place and
    // every other tab keeps its own.
    for (slot, id) in rows.into_iter().zip(reordered) {
        order[slot] = id;
    }
    order
}

/// Block indices in the stored order, then the rest in schema order.
fn blocks_order(stored: &str, tab: Tab, titles: &[&'static str]) -> Vec<usize> {
    let mut order: Vec<usize> = Vec::new();
    for (name, wanted) in entries(stored) {
        if !name.eq_ignore_ascii_case(tab.title()) {
            continue;
        }
        for title in wanted {
            if let Some(index) = titles.iter().position(|t| t.eq_ignore_ascii_case(&title))
                && !order.contains(&index)
            {
                order.push(index);
            }
        }
    }
    let missing: Vec<usize> = (0..titles.len()).filter(|i| !order.contains(i)).collect();
    order.extend(missing);
    order
}

/// `tab:title,title` entries, names kept as written.
fn entries(stored: &str) -> impl Iterator<Item = (String, Vec<String>)> + '_ {
    stored.split('|').filter_map(|entry| {
        let (name, rest) = entry.split_once(':')?;
        let titles = rest.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
        Some((name.trim().to_string(), titles))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inspector_view::schema::rows;

    #[test]
    fn tabs_read_in_the_stored_order_then_the_rest() {
        assert_eq!(tabs(""), Tab::ALL.to_vec());
        assert_eq!(tabs("Export,Light"), [Tab::Export, Tab::Light, Tab::Color, Tab::Film, Tab::Masks, Tab::Retouch]);
        // Unknown and repeated names change nothing.
        assert_eq!(tabs("Export,Bogus,Export"), [Tab::Export, Tab::Light, Tab::Color, Tab::Film, Tab::Masks, Tab::Retouch]);
        assert_eq!(tabs("colour"), [Tab::Color, Tab::Light, Tab::Film, Tab::Masks, Tab::Retouch, Tab::Export]);
    }

    #[test]
    fn a_tabs_sections_read_in_the_stored_order_then_the_rest() {
        let schema = rows();
        let camera = sections(schema, Tab::Light);
        assert!(camera.len() > 2, "the Light tab has sections: {camera:?}");
        let stored = format!("Light:{},{}", camera[2], camera[0]);
        let order = blocks(&stored, Tab::Light, schema);
        assert_eq!(order[..2].to_vec(), vec![camera[2], camera[0]]);
        assert_eq!(order.len(), camera.len(), "no section lost");
        // Another tab's entry does not touch this one.
        assert_eq!(blocks(&format!("Film:{},{}", camera[1], camera[2]), Tab::Light, schema), camera);
        // A title that never existed is dropped.
        assert_eq!(blocks("Light:Nonesuch", Tab::Light, schema), camera);
    }

    #[test]
    fn storing_replaces_one_tabs_entry_and_keeps_the_others() {
        let schema = rows();
        let film = sections(schema, Tab::Film);
        let stored = storing(&[film[1], film[0]], Tab::Film, "");
        assert_eq!(blocks(&stored, Tab::Film, schema).len(), film.len());
        let both = storing(&[film[0]], Tab::Film, &storing(&[film[0]], Tab::Light, ""));
        assert!(entries(&both).count() >= 2, "both tabs stored: {both}");
        // Storing again for the same tab does not duplicate its entry.
        let again = storing(&[film[1], film[0]], Tab::Film, &both);
        assert_eq!(entries(&again).filter(|(name, _)| name.eq_ignore_ascii_case("Film")).count(), 1);
    }

    #[test]
    fn panel_tab_overrides_round_trip_and_default_removes_override() {
        let moved = storing_panel_tab("", "Exposure & Balance", Tab::Film, Tab::Light);
        assert_eq!(panel_tab(&moved, "Exposure & Balance", Tab::Light), Tab::Film);
        assert_eq!(storing_panel_tab(&moved, "Exposure & Balance", Tab::Light, Tab::Light), "");
        assert_eq!(panel_tab("Unknown=Export", "Exposure & Balance", Tab::Light), Tab::Light);
    }

    #[test]
    fn arranging_moves_a_tab_s_sections_and_leaves_other_rows() {
        let schema = rows();
        let light = sections(schema, Tab::Light);
        let plain = arrange(schema, "", Tab::Light);
        assert_eq!(plain, (0..schema.len()).collect::<Vec<_>>(), "no order, no move");
        let stored = format!("Light:{}", light[light.len() - 1]);
        let moved = arrange(schema, &stored, Tab::Light);
        assert_eq!(moved.len(), schema.len(), "every row stays");
        let mut left = moved.clone();
        left.sort_unstable();
        assert_eq!(left, (0..schema.len()).collect::<Vec<_>>(), "no row lost or doubled");
        // The named section now starts the tab.
        let first_light = moved.iter().copied().find(|i| schema[*i].tab == Tab::Light).expect("a Light row");
        assert_eq!(schema[first_light].kind, Kind::Section(light[light.len() - 1]));
        // Rows of other tabs keep their places.
        for (index, row) in schema.iter().enumerate() {
            if row.tab != Tab::Light {
                assert_eq!(moved[index], index);
            }
        }
    }
}
