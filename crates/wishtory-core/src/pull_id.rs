//! Ids of pulls. The games give every pull a number of 19 digits that begins with the second it was made in, and that
//! number sorts pulls in the order they were made. A file may carry these numbers, numbers another tool made up, or
//! none. A pull without an id that can be used gets one from Wishtory.

use crate::{
    clock,
    models::{Game, shared_wish_type},
};

const DAY: i64 = 86_400;
/// Paimon.moe rows were called this before their ids became numbers.
const OLD_PREFIX: &str = "pmoe-";
/// Pulls of one second in one pool that ids can count. A ten-pull has ten.
pub const MOST_IN_A_SECOND: usize = 1_000;

/// Whether an id can be stored and sorted: a number above zero of at most 19 digits. Some tools write `0` for "none".
pub fn is_usable(id: &str) -> bool {
    id.len() <= 19
        && id.bytes().all(|b| b.is_ascii_digit())
        && id.parse::<i64>().is_ok_and(|number| number > 0)
}

/// Whose pulls the ids belong to.
#[derive(Debug, Clone, Copy)]
pub struct Owner<'a> {
    pub game: Game,
    pub uid: &'a str,
    /// The clock of the server the account is on, in hours from UTC.
    pub zone: i32,
}

impl Owner<'_> {
    /// For an id that begins like one of the game's for a pull made at `time`: whether it has all its digits.
    pub fn is_whole(&self, id: &str, time: &str) -> Option<bool> {
        begins_like_the_games(id, time, self.zone).then(|| !is_rounded(id))
    }

    /// Whether an id of the game says that `time` is right: it begins with the hour the pull was made in, and keeps that
    /// even when a tool has rounded it.
    pub fn is_of_the_hour(&self, id: &str, time: &str) -> bool {
        begins_like_the_games(id, time, self.zone)
            && begin_of(id)
                .zip(clock::parse(time))
                .is_some_and(|(hour, at)| {
                    (0..3_600).contains(&(at - i64::from(self.zone) * 3_600 - hour))
                })
    }

    /// Whether only the game can have given this id to a pull made at `time`. Two records with such an id are one
    /// pull whatever else they say, and two such ids are two pulls.
    pub fn got_from_the_game(&self, id: &str, wish_type: &str, time: &str) -> bool {
        !is_rounded(id) && self.began_as_the_games(id, wish_type, time)
    }

    /// The same whatever its last digits are. They only count where the source may have rounded its ids.
    pub fn began_as_the_games(&self, id: &str, wish_type: &str, time: &str) -> bool {
        // One in twenty thousand of the numbers Wishtory makes begins like one of the game's.
        begins_like_the_games(id, time, self.zone)
            && !is_own(id, self.game, self.uid, wish_type, time)
    }
}

#[cfg(test)]
/// Whether an id has the form of the game's for a pull made at `time` on the clock of a server in `zone`.
fn looks_like_the_games(id: &str, time: &str, zone: i32) -> bool {
    begins_like_the_games(id, time, zone) && !is_rounded(id)
}

/// A tool that kept ids as floating-point numbers lost their last digits, and several pulls then share what is left.
/// Those end in zeros or are a multiple of 256, and prove nothing. One in a hundred of the game's own does as well.
fn is_rounded(id: &str) -> bool {
    id.ends_with("00") || id.parse::<i64>().is_ok_and(|number| number % 256 == 0)
}

fn begins_like_the_games(id: &str, time: &str, zone: i32) -> bool {
    let (Some(hour), Some(at)) = (begin_of(id), clock::parse(time)) else {
        return false;
    };
    // The hour the pull was made in; a wrong zone is off by a day at most.
    id.len() == 19 && is_usable(id) && (hour - (at - i64::from(zone) * 3_600)).abs() <= 2 * DAY
}

/// The first ten digits: in an id of the game, a moment in seconds of UTC.
fn begin_of(id: &str) -> Option<i64> {
    id.get(..10)?.parse().ok()
}

/// Paimon.moe's names for the wishes of Genshin. Ids made by older versions depend on them.
fn collection(game: Game, wish_type: &str) -> String {
    let shared = shared_wish_type(game.as_str(), wish_type);
    match (game, shared) {
        (Game::Hk4e, "100") => "beginners".into(),
        (Game::Hk4e, "200") => "standard".into(),
        (Game::Hk4e, "301") => "character-event".into(),
        (Game::Hk4e, "302") => "weapon-event".into(),
        (Game::Hk4e, "500") => "chronicled".into(),
        _ => format!("{}-{shared}", game.as_str()),
    }
}

/// The part of an own id that every pull of one second in one pool has.
fn stem(game: Game, uid: &str, wish_type: &str, time: &str) -> u64 {
    let source = format!("{uid}\0{}\0{time}", collection(game, wish_type));
    let hash = source.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    1_000_000_000_000_000 + hash % 7_000_000_000_000_000
}

/// The id Wishtory gives the pull that is number `place` (from 0) of its second and pool. It follows from the pull
/// alone, so the same file gives the same ids on every PC, and these ids sort in the order of the places.
pub fn own(game: Game, uid: &str, wish_type: &str, time: &str, place: usize) -> String {
    debug_assert!(place < MOST_IN_A_SECOND);
    format!("{}{place:03}", stem(game, uid, wish_type, time))
}

/// The id of a pull whose time was put right. One of our own follows from the time, so it changes with it.
pub fn moved(id: &str, owner: Owner<'_>, wish_type: &str, from: &str, to: &str) -> String {
    let Owner { game, uid, .. } = owner;
    if is_own(id, game, uid, wish_type, from) && !id.starts_with(OLD_PREFIX) {
        let place = id.get(16..).and_then(|n| n.parse().ok()).unwrap_or(0);
        own(game, uid, wish_type, to, place)
    } else {
        id.to_owned()
    }
}

/// Whether Wishtory made this id. `time` is the one the pull had then.
pub fn is_own(id: &str, game: Game, uid: &str, wish_type: &str, time: &str) -> bool {
    id.starts_with(OLD_PREFIX)
        || (id.len() == 19
            && is_usable(id)
            && id.starts_with(&stem(game, uid, wish_type, time).to_string()))
}

/// The number pulls of one second are sorted by.
pub fn place(id: &str) -> i64 {
    id.parse().unwrap_or(0)
}

/// Where a pull of an older version goes among those of its second: by its number; an old Paimon.moe id by the number
/// at its end; and any other text before all numbers, by its letters.
pub fn order(id: &str) -> (bool, u64, &str) {
    let number = id
        .strip_prefix(OLD_PREFIX)
        .and_then(|rest| rest.rsplit('-').next())
        .and_then(|number| number.parse().ok());
    match (number, id.parse()) {
        (Some(number), _) => (false, number, id),
        (None, Ok(number)) => (true, number, id),
        (None, Err(_)) => (false, 0, id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_a_number_above_zero_of_at_most_19_digits() {
        for good in ["1", "0012", "1704395045000000001", "9223372036854775807"] {
            assert!(is_usable(good), "{good}");
        }
        let long = "1".repeat(1_000_000);
        for bad in ["", "0", "0000", "-5", "+5", "1e5", "pmoe-1", "９", &long] {
            assert!(!is_usable(bad), "{}", &bad[..bad.len().min(20)]);
        }
        assert!(!is_usable("9999999999999999999"), "does not fit a column");
    }

    #[test]
    fn the_games_own_ids_are_told_from_made_up_and_rounded_ones() {
        // 2024-01-05 03:04:05 in Asia is 1704395045.
        let of_the_game = |id: &str| looks_like_the_games(id, "2024-01-05 03:04:05", 8);
        assert!(of_the_game("1704394800000000123"));
        assert!(looks_like_the_games(
            "1704394800000000123",
            "2024-01-04 14:04:05",
            -5
        ));
        for other in [
            "1604394800000000123",
            "1704394800000000000",
            "1704394800000000100",
            "1704394800000000256",
            "12",
            "",
            "１704394800000000123",
        ] {
            assert!(!of_the_game(other), "{other}");
        }
        assert!(!looks_like_the_games("1704394800000000123", "yesterday", 8));
    }

    #[test]
    fn own_ids_are_the_ones_older_versions_made_and_are_recognised() {
        let time = "2024-01-05 03:04:05";
        let id = |place| own(Game::Hk4e, "800000009", "301", time, place);
        // Written down from version 0.8.1.
        assert_eq!(id(0), "7304874609111952000");
        assert_eq!(id(0), own(Game::Hk4e, "800000009", "400", time, 0));
        assert!(id(9) < id(10) && id(10) < id(999));
        let is = |id: &str| is_own(id, Game::Hk4e, "800000009", "400", time);
        assert!(is(&id(0)) && is(&id(999)) && is("pmoe-character-event-3"));
        assert!(!is_own(&id(0), Game::Hk4e, "800000009", "302", time));
        assert!(!is("1704395045000000001") && !is("") && !is(&id(0)[..18]));
        let warp = own(Game::Hkrpg, "800000009", "11", time, 0);
        assert!(warp != id(0) && is_own(&warp, Game::Hkrpg, "800000009", "11", time));
    }

    #[test]
    fn a_number_of_our_own_is_never_taken_for_the_games() {
        // Of the numbers for one second, those of a few UIDs in a hundred thousand begin like the second itself.
        let time = "2024-01-05 03:04:05";
        let alike: Vec<(String, String)> = (800_000_000..800_100_000)
            .map(|uid: u32| uid.to_string())
            .map(|uid| (own(Game::Hk4e, &uid, "301", time, 1), uid))
            .filter(|(id, _)| looks_like_the_games(id, time, 8))
            .collect();
        assert!(!alike.is_empty());
        for (id, uid) in &alike {
            let owner = Owner {
                game: Game::Hk4e,
                uid,
                zone: 8,
            };
            assert!(!owner.got_from_the_game(id, "301", time), "{uid} {id}");
            assert!(owner.got_from_the_game("1704394800000000123", "301", time));
        }
    }

    #[test]
    fn old_ids_are_ordered_by_the_number_at_their_end() {
        let mut ids = [
            "20",
            "pmoe-character-event-10",
            "3",
            "pmoe-character-event-2",
            "b",
            "a",
        ];
        ids.sort_by_key(|id| order(id));
        assert_eq!(
            ids,
            [
                "a",
                "b",
                "pmoe-character-event-2",
                "pmoe-character-event-10",
                "3",
                "20"
            ]
        );
    }
}
