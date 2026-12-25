//! What the versions before data version 6 made of a pull that two sources had, for the upgrade and for the files they
//! wrote.
//!
//! From 0.0.4 on they compared a row that came with an id they did not know with the saved ones of its second: the same
//! wish type, rarity and name meant the same pull. So two rows they kept that are alike in all of these are two pulls,
//! as in a ten-pull with the same weapon twice. A row that differs in one of them, although it is the same item, came
//! from a source with another language, another channel number or another idea of the rarity: that is one pull, saved
//! once more.

use super::items::{Trust, copies_among};
use crate::{
    identity::{Item, Names, Number, fold, same_item},
    models::{Game, Pull, shared_wish_type},
};

/// What older versions compared, as a row has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spelled {
    wish_type: String,
    rank: u8,
    name: String,
}

impl Spelled {
    /// For a row as it was written, before anything about it is put right, with the rarity it said.
    pub fn of(pull: &Pull, rank: u8) -> Self {
        let words = pull.name.split_whitespace().collect::<Vec<_>>().join(" ");
        Self {
            wish_type: pull.gacha_type.trim().to_owned(),
            rank,
            // Without a name they went by the number of the item.
            name: if words.is_empty() {
                pull.item_id.trim().to_lowercase()
            } else {
                words.to_lowercase()
            },
        }
    }
}

/// Takes the item number off a row of an older version when it belongs to another item than the name. Returns whether
/// it is certain which item the row is.
pub fn check_the_number(names: &Names, game: Game, pull: &mut Pull) -> bool {
    let number = names.number_beside_the_name(game, pull);
    if number == Number::OfAnother {
        pull.item_id.clear();
    }
    number != Number::Unproven
}

/// A row an older version saved, with what is known about it now.
pub struct OldRow<'a> {
    pub id: &'a str,
    pub wish_type: &'a str,
    pub spelled: &'a Spelled,
    pub item: &'a Item,
    /// Whether `item` is certain; see [`check_the_number`]. When it is not, only the names count.
    pub is_certain: bool,
    pub trust: Trust,
}

fn is_one_item(a: &OldRow<'_>, b: &OldRow<'_>) -> bool {
    if a.is_certain && b.is_certain {
        same_item(a.item, b.item)
    } else {
        fold(&a.spelled.name) == fold(&b.spelled.name)
    }
}

/// Of the rows of one second, those that are the pull of another row once more: which row that is, for each of them.
/// As many rows of an item stay as the spelling with the most of them has.
pub fn second_copies(game: Game, rows: &[OldRow<'_>]) -> Vec<Option<usize>> {
    let wish = |row: &OldRow<'_>| shared_wish_type(game.as_str(), row.wish_type).to_owned();
    let mut copy_of = vec![None; rows.len()];
    let mut of_items: Vec<Vec<usize>> = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let same = of_items.iter_mut().find(|others| {
            let other = &rows[others[0]];
            wish(other) == wish(row) && is_one_item(other, row)
        });
        match same {
            Some(others) => others.push(at),
            None => of_items.push(vec![at]),
        }
    }
    for places in of_items.iter().filter(|places| places.len() > 1) {
        let compared: Vec<_> = places
            .iter()
            .map(|at| (rows[*at].trust, rows[*at].id, rows[*at].spelled))
            .collect();
        for (at, original) in places.iter().zip(copies_among(&compared, |a, b| a != b)) {
            copy_of[*at] = original.map(|original| places[original]);
        }
    }
    copy_of
}
