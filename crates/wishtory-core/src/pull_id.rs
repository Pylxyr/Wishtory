//! Ids of pulls. The games give every pull a number of 19 digits that begins with a moment up to an hour before it was
//! made, and that number sorts pulls in the order they were made. A file may carry these numbers, numbers another tool
//! made up, or none. A pull without an id that can be used gets one from Wishtory.
//!
//! What is known about the numbers of the games: every one of Star Rail and Zenless ends in the last two digits of the
//! UID, and some of Genshin do. So nothing follows from another ending in Genshin, and in the other two only once the game
//! itself has shown it for the account.

use crate::{
    clock,
    models::{Game, shared_wish_type},
};
use std::ops::RangeInclusive;

const DAY: i64 = 86_400;
const HOUR: i64 = 3_600;
/// Paimon.moe rows were called this before their ids became numbers.
const OLD_PREFIX: &str = "pmoe-";
/// Pulls of one second in one pool that ids can count. A ten-pull has ten.
pub const MOST_IN_A_SECOND: usize = 500;
/// The clock of the servers in China. Some tools write every time on it, whatever server the account is on.
pub const OF_MANY_TOOLS: i32 = 8;
/// Where in its hour an id of the game can begin, in seconds: at the full hour, or six minutes later.
const BEGINS: [i64; 2] = [0, 360];
/// So many records of the game have to agree before they show how all ids of an account end.
const ENOUGH_TO_SEE: usize = 10;

/// Whether an id can be stored and sorted: a number above zero of at most 19 digits. Some tools write `0` for "none".
pub fn is_usable(id: &str) -> bool {
    number(id).is_some()
}

fn number(id: &str) -> Option<i64> {
    let is_plain = id.len() <= 19 && id.bytes().all(|b| b.is_ascii_digit());
    id.parse().ok().filter(|number| is_plain && *number > 0)
}

/// Where the id of a pull is from, as far as it can be told. An earlier one is worth more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// The pull is the game's own record.
    Record,
    /// Only the game can have given it.
    Game,
    /// The game may have given it, but a tool that rounds may have changed its last digits.
    Unclear,
    /// Another tool made it up.
    Tool,
    /// Wishtory made it up.
    Own,
    /// There is none that can be used.
    None,
}

impl Origin {
    /// Whether the id has the digits the game gave it, or most of them.
    pub fn is_the_games(self) -> bool {
        self <= Self::Unclear
    }
}

/// Whether two ids can belong to one pull. Two ids of the game are two pulls; one that was rounded can be any it can
/// have been made of; and all others say nothing.
pub fn can_be_one_pull((a, id): (Origin, &str), (b, other): (Origin, &str)) -> bool {
    if id == other || !a.is_the_games() || !b.is_the_games() {
        return true;
    }
    let (Some(x), Some(y)) = (number(id), number(other)) else {
        return true;
    };
    match (a, b) {
        (Origin::Unclear, Origin::Unclear) => {
            // Two tools have rounded in two ways, or one has and the other did not need to. What one way made two
            // numbers of was two numbers before.
            let one_way = way_it_was_written(x).filter(|way| way_it_was_written(y) == Some(*way));
            let (x, y) = (made_of(x), made_of(y));
            one_way.is_none() && x.start() <= y.end() && y.start() <= x.end()
        }
        (Origin::Unclear, _) => is_rounded_from(x, y),
        (_, Origin::Unclear) => is_rounded_from(y, x),
        _ => false,
    }
}

/// What is left of an id that was kept as a floating-point number, as most programs write it: with the fewest digits
/// that still stand for the same one.
#[expect(clippy::cast_precision_loss, reason = "that is what those tools do")]
fn as_float_text(id: i64) -> Option<i64> {
    (id as f64).to_string().parse().ok()
}

/// The same written with all its digits, which are a multiple of 256.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "that is what those tools do"
)]
fn as_float(id: i64) -> i64 {
    id as f64 as i64
}

/// Whether this is how a tool writes all digits of such a number.
fn is_float(id: i64) -> bool {
    as_float(id) == id
}

/// Whether this is how a tool writes such a number with the fewest digits.
fn is_float_text(id: i64) -> bool {
    id % 100 == 0 && as_float_text(id) == Some(id)
}

/// The ways to write a floating-point number that show in its digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Written {
    WithAllDigits,
    WithTheFewest,
}

/// `None` when more than one way leads to this number. A spreadsheet leaves four zeros.
fn way_it_was_written(rounded: i64) -> Option<Written> {
    match (is_float(rounded), is_float_text(rounded)) {
        (true, false) => Some(Written::WithAllDigits),
        (false, true) if zeros_at_the_end(rounded) < 10_000 => Some(Written::WithTheFewest),
        _ => None,
    }
}

/// Whether a tool that rounds could have written this number.
fn can_be_rounded(id: i64) -> bool {
    is_float(id) || is_float_text(id)
}

/// Whether a tool could have written `rounded` for the pull with this id.
fn is_rounded_from(rounded: i64, id: i64) -> bool {
    if as_float(id) == rounded || (rounded % 100 == 0 && as_float_text(id) == Some(rounded)) {
        return true;
    }
    // A spreadsheet has fifteen digits and cuts the others off; other programs round to fewer digits too.
    let zeros = zeros_at_the_end(rounded);
    zeros >= 10_000 && (id - id % zeros == rounded || (id - rounded).abs() <= zeros / 2)
}

/// 1,000 for a number that ends in three of them.
fn zeros_at_the_end(number: i64) -> i64 {
    std::iter::successors(Some(1_i64), |step| step.checked_mul(10))
        .take_while(|step| number % step == 0)
        .last()
        .unwrap_or(1)
}

/// The ids a tool could have written this one for.
fn made_of(rounded: i64) -> RangeInclusive<i64> {
    let whole = as_float(rounded);
    let zeros = zeros_at_the_end(rounded);
    if zeros >= 10_000 {
        (rounded - zeros / 2).min(whole - 128)..=(rounded + zeros - 1).max(whole + 128)
    } else {
        whole - 128..=whole + 128
    }
}

/// Whether two ids of the game say which of their pulls came first. One that was rounded does not beside an id it can
/// have been made of.
pub fn show_an_order((a, id): (Origin, &str), (b, other): (Origin, &str)) -> bool {
    let of = |origin, id| {
        let id = number(id)?;
        Some(if origin == Origin::Unclear {
            made_of(id)
        } else {
            id..=id
        })
    };
    let (Some(x), Some(y)) = (of(a, id), of(b, other)) else {
        return false;
    };
    x.end() <= y.start() || y.end() <= x.start()
}

/// Whether an id is one a tool that rounds could have written.
pub fn looks_rounded(id: &str) -> bool {
    number(id).is_some_and(can_be_rounded)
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
    /// Every id of Star Rail and Zenless ends in the last two digits of the UID, and some of Genshin do.
    pub fn ends_like_the_uid(&self, id: &str) -> bool {
        let end = self.uid.len().checked_sub(2);
        end.and_then(|from| self.uid.get(from..))
            .is_some_and(|end| id.ends_with(end))
    }

    /// Of two ids of one pull that both look rounded, whether this one is nearer to what the game gave: fewer ids can
    /// have become it, or it ends as the game's do. Two zeros say nothing in Genshin, where tools write them more often
    /// than the game. The rest only makes sure that two sources never take turns.
    pub fn is_nearer(&self, id: &str, than: &str) -> bool {
        let ends_as_the_games_do = |id: &str| {
            self.ends_like_the_uid(id) && !(self.game == Game::Hk4e && id.ends_with("00"))
        };
        let says = |id: &str| {
            let of = number(id).map(|number| (made_of(number), zeros_at_the_end(number), number));
            of.map(|(made_of, zeros, number)| {
                let width = made_of.end() - made_of.start();
                (width, !ends_as_the_games_do(id), zeros, number)
            })
        };
        says(id).zip(says(than)).is_some_and(|(a, b)| a < b)
    }

    /// Whether an id of the game says that `time` is right: it begins with the hour the pull was made in, and keeps that
    /// even when a tool has rounded it.
    pub fn is_of_the_hour(&self, id: &str, time: &str) -> bool {
        looks_like_the_games(id, time)
            && since_its_begin(id, time, self.zone)
                .is_some_and(|seconds| (0..HOUR).contains(&seconds))
    }
}

/// Whether an id has the length of the game's and begins about when the pull was made. A wrong clock is off by a day at
/// most.
fn looks_like_the_games(id: &str, time: &str) -> bool {
    id.len() == 19
        && is_usable(id)
        && since_its_begin(id, time, 0).is_some_and(|seconds| seconds.abs() <= 2 * DAY)
}

/// The seconds from the moment an id begins with to `time` on the clock of `zone`.
fn since_its_begin(id: &str, time: &str, zone: i32) -> Option<i64> {
    let begin: i64 = id.get(..10)?.parse().ok()?;
    Some(clock::parse(time)? - i64::from(zone) * HOUR - begin)
}

/// How the game's ids for one account look, as far as that is known.
#[derive(Debug, Clone)]
pub struct Form<'a> {
    owner: Owner<'a>,
    /// The clocks a time can be on. The hour an id begins with has to be that of its pull on one of them.
    clocks: Vec<i32>,
    /// Whether the game has shown that all ids of the account end like its UID. In Genshin only some do, and ten of them
    /// are often one ten-pull, so they show nothing.
    all_end_like_the_uid: bool,
}

impl<'a> Form<'a> {
    pub fn of(owner: Owner<'a>) -> Self {
        Self {
            owner,
            clocks: vec![owner.zone, owner.game.server_zone(owner.uid), OF_MANY_TOOLS],
            all_end_like_the_uid: false,
        }
    }

    /// Takes the id and the time of every record of the game that is saved, which show what holds for the others.
    #[must_use]
    pub fn as_seen_in<'b>(mut self, records: impl Iterator<Item = (&'b str, &'b str)>) -> Self {
        let (mut seen, mut like_the_uid) = (0, 0);
        for (id, time) in records {
            seen += 1;
            like_the_uid += usize::from(self.owner.ends_like_the_uid(id));
            // Nobody has looked at the ids of every server; they may begin with the hour of another clock.
            if let Some(seconds) = since_its_begin(id, time, self.owner.zone)
                && looks_like_the_games(id, time)
                && let Ok(hours) = i32::try_from(seconds.div_euclid(HOUR))
                && !self.clocks.contains(&(self.owner.zone + hours))
            {
                self.clocks.push(self.owner.zone + hours);
            }
        }
        self.all_end_like_the_uid =
            self.owner.game != Game::Hk4e && seen >= ENOUGH_TO_SEE && like_the_uid == seen;
        self
    }

    /// Where the id of a pull from a file is from. An app that fills in ids makes them of the second of the pull, or
    /// counts back from the next pull that has one; the game never gives an id that begins after its pull.
    pub fn origin(&self, id: &str, wish_type: &str, time: &str) -> Origin {
        let Some(number) = number(id) else {
            return if id.starts_with(OLD_PREFIX) {
                Origin::Own
            } else {
                Origin::None
            };
        };
        if is_own(id, self.owner.game, self.owner.uid, wish_type, time) {
            return Origin::Own;
        }
        if !looks_like_the_games(id, time) {
            return Origin::Tool;
        }
        let since: Vec<i64> = self
            .clocks
            .iter()
            .filter_map(|zone| since_its_begin(id, time, *zone))
            .collect();
        let is_of_the_hour = since.iter().any(|seconds| (0..HOUR).contains(seconds));
        let begin = number / 1_000_000_000;
        let is_made_of_the_time = since.contains(&0) && !BEGINS.contains(&begin.rem_euclid(HOUR));
        let can_be_rounded = can_be_rounded(number);
        let has_another_end =
            self.all_end_like_the_uid && !can_be_rounded && !self.owner.ends_like_the_uid(id);
        if !is_of_the_hour || is_made_of_the_time || has_another_end {
            Origin::Tool
        } else if can_be_rounded {
            Origin::Unclear
        } else {
            Origin::Game
        }
    }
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

/// The place an own id gives its pull in its second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// From 0, counted through all pulls of the second and pool, whatever ids the others have. So the ids alone keep
    /// the order, wherever they go.
    pub at: usize,
    /// Whether a source showed that the pull belongs there. A better one may still move it.
    pub is_sure: bool,
}

impl Place {
    /// In an own id, places nobody is sure of are counted from here.
    const UNSURE: usize = MOST_IN_A_SECOND;

    pub fn sure(at: usize) -> Self {
        Self { at, is_sure: true }
    }

    fn number(self) -> usize {
        self.at + if self.is_sure { 0 } else { Self::UNSURE }
    }

    /// The one in an own id.
    pub fn of(id: &str) -> Option<Self> {
        let number: usize = id.get(16..)?.parse().ok()?;
        let is_sure = number < Self::UNSURE;
        Some(Self {
            at: if is_sure {
                number
            } else {
                number - Self::UNSURE
            },
            is_sure,
        })
    }
}

/// The id Wishtory gives the pull at a place of its second and pool. It follows from the pull alone, so the same file
/// gives the same ids on every PC, and these ids sort in the order of the places.
pub fn own_at(game: Game, uid: &str, wish_type: &str, time: &str, place: Place) -> String {
    format!("{}{:03}", stem(game, uid, wish_type, time), place.number())
}

/// The same for a place that is sure.
#[cfg(test)]
pub fn own(game: Game, uid: &str, wish_type: &str, time: &str, place: usize) -> String {
    own_at(game, uid, wish_type, time, Place::sure(place))
}

/// The id of a pull whose time was put right. One of our own follows from the time, so it changes with it.
pub fn moved(id: &str, owner: Owner<'_>, wish_type: &str, from: &str, to: &str) -> String {
    let Owner { game, uid, .. } = owner;
    match Place::of(id) {
        Some(place) if id.len() == 19 && is_own(id, game, uid, wish_type, from) => {
            own_at(game, uid, wish_type, to, place)
        }
        _ => id.to_owned(),
    }
}

/// Whether Wishtory made this id. `time` is the one the pull had then.
pub fn is_own(id: &str, game: Game, uid: &str, wish_type: &str, time: &str) -> bool {
    id.starts_with(OLD_PREFIX)
        || (id.len() == 19
            && is_usable(id)
            && id.starts_with(&stem(game, uid, wish_type, time).to_string()))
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

    /// 2024-01-05 03:04:05 in Asia is 1704395045, and the hour begins at 1704394800.
    const TIME: &str = "2024-01-05 03:04:05";

    fn owner(uid: &str, zone: i32) -> Owner<'_> {
        Owner {
            game: Game::Hk4e,
            uid,
            zone,
        }
    }

    #[test]
    fn the_games_own_ids_are_told_from_made_up_and_rounded_ones() {
        let asia = Form::of(owner("800000009", 8));
        let of = |id: &str| asia.origin(id, "301", TIME);
        for (id, origin) in [
            ("1704394800000000123", Origin::Game),
            // Six minutes before the hour, and six minutes past it, when the pull was made already.
            ("1704394440000000123", Origin::Game),
            ("1704395160000000123", Origin::Tool),
            ("1704394800000000256", Origin::Unclear),
            ("1704394800000000000", Origin::Unclear),
            // The second of the pull, and a moment after it.
            ("1704395045000000001", Origin::Tool),
            ("1704395046000000001", Origin::Tool),
            ("1604394800000000123", Origin::Tool),
            ("12", Origin::Tool),
            ("", Origin::None),
            ("0", Origin::None),
            ("１704394800000000123", Origin::None),
            ("pmoe-character-event-3", Origin::Own),
        ] {
            assert_eq!(of(id), origin, "{id}");
        }
        let america = Form::of(owner("600000001", -5));
        let id = "1704394800000000123";
        assert_eq!(
            america.origin(id, "301", "2024-01-04 14:04:05"),
            Origin::Game
        );
        assert_eq!(asia.origin(id, "301", "yesterday"), Origin::Tool);
        // A pull made in the first second of an hour begins with it too.
        assert_eq!(asia.origin(id, "301", "2024-01-05 03:00:00"), Origin::Game);
    }

    #[test]
    fn records_show_how_the_ids_of_an_account_look() {
        let ids: Vec<String> = (0..10).map(|n| format!("17043948000000{n:03}09")).collect();
        let records = |count: usize| ids[..count].iter().map(|id| (id.as_str(), TIME));
        let of_genshin = owner("800000009", 8);
        let of_star_rail = Owner {
            game: Game::Hkrpg,
            ..of_genshin
        };
        let form = || Form::of(of_star_rail);
        let of = |form: &Form<'_>, id| form.origin(id, "301", TIME);
        let another = "1704394800000000123";
        // Some ids of Genshin end so by chance, and the others are as good.
        let seen = Form::of(of_genshin).as_seen_in(records(10));
        assert_eq!(of(&seen, another), Origin::Game);
        assert_eq!(of(&form().as_seen_in(records(9)), another), Origin::Game);
        assert_eq!(of(&form().as_seen_in(records(10)), another), Origin::Tool);
        let with_another = records(10).chain([(another, TIME)]);
        assert_eq!(of(&form().as_seen_in(with_another), another), Origin::Game);

        // A server whose ids begin with the hour of another clock.
        let late = ("1704402000000000123", TIME);
        assert_eq!(of(&form(), late.0), Origin::Tool);
        let seen = form().as_seen_in([late].into_iter());
        assert_eq!(of(&seen, "1704402000000000456"), Origin::Game);
    }

    #[test]
    fn a_rounded_id_can_be_any_it_was_made_of() {
        let one = |a: (Origin, &str), b: (Origin, &str)| can_be_one_pull(a, b);
        let whole = "1704394800000000234";
        for (rounded, can_be) in [
            // A program with floating-point numbers, by the fewest digits and by all; and a spreadsheet, both ways.
            ("1704394800000000300", true),
            ("1704394800000000256", true),
            ("1704394800000000000", true),
            ("1704394800000000512", false),
            ("1704394800000000500", false),
            ("1704394800000100000", false),
        ] {
            let fits = one((Origin::Unclear, rounded), (Origin::Game, whole));
            assert_eq!(fits, can_be, "{rounded}");
        }
        assert!(!one(
            (Origin::Game, whole),
            (Origin::Game, "1704394800000000235")
        ));
        assert!(one((Origin::Game, whole), (Origin::Tool, "5")));
        assert!(one(
            (Origin::Own, "7304874609111952000"),
            (Origin::Tool, "5")
        ));
    }

    #[test]
    fn a_place_nobody_is_sure_of_stays_so_in_the_id() {
        for place in [
            Place::sure(0),
            Place::sure(9),
            Place {
                at: 3,
                is_sure: false,
            },
        ] {
            let id = own_at(Game::Hk4e, "800000009", "301", TIME, place);
            assert_eq!(Place::of(&id), Some(place));
            assert!(is_own(&id, Game::Hk4e, "800000009", "400", TIME));
            let to = "2024-01-04 14:04:05";
            let moved = moved(&id, owner("800000009", -5), "301", TIME, to);
            assert_eq!(moved, own_at(Game::Hk4e, "800000009", "301", to, place));
        }
        let of_the_game = "1704394800000000123";
        let to = "2024-01-04 14:04:05";
        let stays = moved(of_the_game, owner("800000009", -5), "301", TIME, to);
        assert_eq!(stays, of_the_game);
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
            .filter(|(id, _)| looks_like_the_games(id, time))
            .collect();
        assert!(!alike.is_empty());
        for (id, uid) in &alike {
            let form = Form::of(owner(uid, 8));
            assert_eq!(form.origin(id, "301", time), Origin::Own, "{uid} {id}");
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
