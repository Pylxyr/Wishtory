//! Reading UIGF and SRGF files.

pub(super) mod large;

use super::{
    APP_NAME, ImportSummary, Impossible, Possible, coverage,
    export::{
        BACKUP_SECTION, ID_IS_WHOLE, IS_PROVEN, MAYBE_TWICE, RANK_IS_WORKED_OUT, nicknames_in,
    },
    is_newest_first, normalize_lang, paimon,
    part::{Fields, Part},
};
use crate::{
    analysis::{AnalysedPull, Analysis, GameData},
    banners::{BannerIndex, in_their_time},
    catalog::BannerSet,
    clock,
    db::{
        AccountPulls, Answer, Checked, Copies, Db, FileAccount, FileWriter, Joined, Nickname, Note,
        OldRow, Said, SavedAccount, Spelled, Stretch, Twice, are_all_pulls, check_the_number,
        copies_under_another_name, settle,
    },
    error::AppError,
    identity::{Item, Names, RankFrom},
    import_progress::Progress,
    logging::Level,
    models::{
        Game, Pool, Pull, has_a_rerun_channel, is_rerun_gacha_type, is_uid, shared_wish_type,
    },
    pull_id::{self, Form, OF_MANY_TOOLS, Origin, Owner},
    rules,
};
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
};

/// The parts of a file.
const FILE: [&str; 6] = ["info", "list", "hk4e", "hkrpg", "nap", BACKUP_SECTION];

/// What a file says about itself and about an account. The older formats have both in one part.
pub type About<'a> = Fields<'a, 12>;
pub const ABOUT: [&str; 12] = [
    "version",
    "srgf_version",
    "uigf_version",
    "export_app",
    "export_timestamp",
    "uid",
    "lang",
    "timezone",
    "region_time_zone",
    coverage::FIELD,
    coverage::ANSWERS,
    "list",
];

type RowFields<'a> = Fields<'a, 17>;
const ROW: [&str; 17] = [
    "id",
    "time",
    "gacha_type",
    "uigf_gacha_type",
    "wishtory_gacha_type",
    "gacha_id",
    "item_id",
    "wishtory_item_id",
    "name",
    "item_type",
    "rank_type",
    "count",
    "lang",
    "wishtory_lang",
    "wishtory_rank",
    "wishtory_id",
    "wishtory_pull",
];

/// The number of rows held at once. UIGF v4 releases each account after its merge.
pub(super) const MAX_PULLS: usize = 200_000;

/// Twice the text that the pulls of a real file have. It is in memory several times while they are saved.
const MAX_TEXT: usize = 40 * 1024 * 1024;

/// A list of more accounts is not that of a person. A file with one for every pull would keep the app busy for minutes.
pub const MAX_ACCOUNTS: usize = 1_000;

pub fn too_many_accounts() -> AppError {
    AppError::Format(
        "it lists more than 1,000 accounts. Nothing was changed. Export fewer accounts at a time."
            .into(),
    )
}

/// Reads a history file of any supported format and saves its pulls.
pub fn import(
    db: &Db,
    banners: &BannerSet,
    text: impl Into<String>,
) -> Result<ImportSummary, AppError> {
    read_text(db, banners, text.into(), &Progress::default())
}

pub(crate) fn read_text(
    db: &Db,
    banners: &BannerSet,
    text: String,
    progress: &Progress,
) -> Result<ImportSummary, AppError> {
    let root = Part::checked_file(text.trim_start_matches('\u{feff}'), Some(&progress.control));
    progress.control.check()?;
    let root = root.map_err(|_| AppError::DAMAGED_HISTORY)?;
    if !root.is_object() {
        return Err(AppError::UNSUPPORTED_HISTORY);
    }
    let parts = root.history(&FILE)?;
    progress.control.check()?;
    let nicknames = nicknames_in(parts.get(BACKUP_SECTION));
    let has_games = Game::ALL
        .iter()
        .any(|game| parts.get(game.as_str()).is_some());
    let has_list = parts.get("list").is_some();
    let file = if paimon::is_backup(root) {
        if has_games || has_list {
            return Err(AppError::DAMAGED_HISTORY);
        }
        paimon::read(db, banners, root, progress)?
    } else {
        let info = parts
            .get("info")
            .ok_or(AppError::UNSUPPORTED_HISTORY)?
            .history(&ABOUT)?;
        if version_of(&info).is_some() {
            if has_list {
                return Err(AppError::DAMAGED_HISTORY);
            }
            return import_v4(
                db,
                banners,
                &info,
                &nicknames,
                progress,
                |reader, writer| {
                    for game in Game::ALL {
                        let mut entries = Vec::new();
                        for account in ReadFile::accounts_of(parts.get(game.as_str()))? {
                            progress.control.check()?;
                            let account = account.history(&ABOUT)?;
                            entries.push((account.text("uid"), (account, account.get("list"))));
                        }
                        for (uid, entries) in grouped(entries) {
                            reader.save_group(writer, game, uid, &entries)?;
                        }
                    }
                    Ok(has_games)
                },
            );
        }
        if has_games {
            return Err(AppError::DAMAGED_HISTORY);
        }
        read_older(db, banners, &parts, &info, progress)?
    };
    drop(text); // as large as the file, and everything is read
    let mut summary = file.summary;
    let heads: Vec<Head> = file.accounts.iter().map(Head::of).collect();
    // Every account of the file is read first and stored in one transaction, so a file that fails halfway never
    // leaves a partial import behind. A cloud backup also has nicknames, which UIGF has no place for.
    let saved = db.save_with_progress(file.accounts, &nicknames, progress)?;
    for (from, saved) in heads.iter().zip(&saved.accounts) {
        summary.saved(&from.uid, saved);
    }
    summary.safety_copy_id = saved.safety_copy_id;
    let undo = summary.safety_copy_id.clone();
    after_saving(db, undo.as_deref(), || {
        for (from, saved) in heads.iter().zip(&saved.accounts) {
            let nobody_knows = db.items_without_rarity(from.game, &from.uid)?;
            summary.without_rarity(&nobody_knows, &from.uid);
            if !saved.added.is_empty() {
                let account = db.load(from.game, &from.uid)?;
                say_what_nothing_shows(db, account, banners, from, &saved.added, &mut summary);
            }
        }
        Ok(())
    });
    Ok(finished(summary))
}

fn finished(mut summary: ImportSummary) -> ImportSummary {
    if summary.accounts == 0 && summary.skipped == 0 {
        summary.warnings.push("This file has no pulls. Check the account and date range in the other app, then export again.".into());
    }
    summary
}

/// What is still asked about an account of a file when its pulls are saved.
struct Head {
    game: Game,
    uid: String,
    is_ours: bool,
}

impl Head {
    fn of(from: &FileAccount) -> Self {
        Self {
            game: from.account.game,
            uid: from.account.uid.clone(),
            is_ours: from.is_ours,
        }
    }
}

/// Looks at what an import saved. The pulls are in the history by now, so a problem only costs the remarks about them. A
/// fault in the code is worse: the pages look at the history in the same way and would all fail. So the import is taken
/// back with the safety copy `undo`, and the fault goes on to whoever tells the person.
pub(super) fn after_saving(
    db: &Db,
    undo: Option<&str>,
    look: impl FnOnce() -> Result<(), AppError>,
) {
    let fault = match catch_unwind(AssertUnwindSafe(look)) {
        Ok(Ok(())) => return,
        Ok(Err(e)) => {
            wlog!(Level::Warn, "import: saved, but not looked at: {e}");
            return;
        }
        Err(fault) => fault,
    };
    if let Some(Err(e)) = undo.map(|copy| db.undo_import(copy)) {
        wlog!(Level::Error, "import: saved, and not taken back: {e}");
        return; // the answer has to say that the pulls are there
    }
    resume_unwind(fault);
}

/// Says what may be wrong with the pulls that were added, where no other source can be asked. The person can: with a
/// refresh, or a file from somewhere else.
fn say_what_nothing_shows(
    db: &Db,
    account: Option<SavedAccount>,
    banners: &BannerSet,
    from: &Head,
    added: &[String],
    summary: &mut ImportSummary,
) {
    let (game, uid) = (from.game, from.uid.as_str());
    let Some(account) = account else { return };
    let added: HashSet<&str> = added.iter().map(String::as_str).collect();
    let names = db.names();
    let data = GameData {
        names: &names,
        banners,
        rules: &rules::BUNDLED,
    };
    let analysis = Analysis::new(account, data);
    for run in &analysis.pools {
        for hole in &run.holes {
            let row = &analysis.pulls[hole.from..=hole.pull];
            let mut of_the_pool = row.iter().filter(|pull| pull.pool == Some(run.pool));
            if of_the_pool.any(|pull| added.contains(pull.id.as_str())) {
                let last = &analysis.pulls[hole.pull];
                summary.has_a_hole(uid, &run.label, hole.proof, &last.time);
            }
        }
    }
    if !from.is_ours {
        let index = BannerIndex::new(&banners.banners, game, analysis.timezone);
        let can_be_a_rerun = |pull: &&AnalysedPull| {
            let is_open = |rerun| !index.live(rerun, clock::parse(&pull.time)).is_empty();
            added.contains(pull.id.as_str()) && pull.pool.and_then(Pool::rerun).is_some_and(is_open)
        };
        summary.maybe_of_a_rerun(uid, analysis.pulls.iter().filter(can_be_a_rerun).count());
    }
}

/// A file that was understood but not saved yet.
pub struct ReadFile<'a> {
    pub progress: &'a Progress,
    pub summary: ImportSummary,
    pub accounts: Vec<FileAccount>,
    /// The rows of all lists so far, whatever is in them.
    rows: usize,
    /// How long the texts of all pulls are that are kept so far.
    text: usize,
}

/// Counts the text of pulls while they are read.
#[derive(Clone, Copy, Default)]
pub struct TextCount(usize);

impl TextCount {
    pub fn count(&mut self, pull: &Pull) -> Result<(), AppError> {
        self.count_with_language(pull, &pull.lang)
    }

    /// A file can give all pulls the language of the account.
    pub(super) fn count_with_language(&mut self, pull: &Pull, lang: &str) -> Result<(), AppError> {
        let texts = [
            &pull.id,
            &pull.game,
            &pull.uid,
            &pull.gacha_type,
            &pull.gacha_id,
            &pull.item_id,
            &pull.name,
            &pull.item_type,
            &pull.time,
            lang,
        ];
        self.0 += texts.iter().map(|text| text.len()).sum::<usize>();
        if self.0 > MAX_TEXT {
            return Err(AppError::Format(
                "the names and numbers in it are far longer than those of a wish history. Nothing was changed. Export a shorter date range.".into(),
            ));
        }
        Ok(())
    }
}

impl<'p> ReadFile<'p> {
    pub fn new(progress: &'p Progress) -> Self {
        Self {
            progress,
            summary: ImportSummary::default(),
            accounts: Vec::new(),
            rows: 0,
            text: 0,
        }
    }

    /// The rows of a list of pulls. A file with more of them than anybody has is refused before they take any memory.
    pub fn rows_of<'a>(&mut self, list: Option<Part<'a>>) -> Result<Vec<Part<'a>>, AppError> {
        let room = MAX_PULLS - self.rows;
        self.progress.control.check()?;
        let (rows, count) = Part::list(list)?.pull_rows(room, self.progress);
        self.progress.control.check()?;
        if count > room {
            return Err(AppError::Format(
                "it lists more than 200,000 pulls. Nothing was changed. Export a shorter date range.".into(),
            ));
        }
        self.rows += count;
        // An account may now take seconds to identify and merge. Don't leave
        // the last batch of its rows out of the number on the page.
        if count > 512 {
            self.progress.report()?;
        }
        Ok(rows)
    }

    /// The accounts of a game.
    fn accounts_of(list: Option<Part<'_>>) -> Result<Vec<Part<'_>>, AppError> {
        let Some(list) = list else {
            return Ok(Vec::new());
        };
        let (accounts, count) = Part::list(Some(list))?.items(MAX_ACCOUNTS);
        if count > MAX_ACCOUNTS {
            return Err(too_many_accounts());
        }
        Ok(accounts)
    }

    pub fn text_so_far(&self) -> TextCount {
        TextCount(self.text)
    }

    /// Keeps an account that has something to save. One without a usable pull must not appear in the app.
    pub fn keep(&mut self, from: FileAccount, text: TextCount) {
        self.text = text.0;
        if !from.account.pulls.is_empty() {
            self.summary.accounts += 1;
            self.accounts.push(from);
        }
    }
}

/// The format is also written to the log. Even a damaged version can identify
/// the format, but only a short dotted number belongs in the message.
fn format_name(format: &str, version: &str, fallback: &str) -> String {
    let version = super::part::clean("version", version);
    let number = version.strip_prefix('v').unwrap_or(version);
    if number
        .split('.')
        .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    {
        format!("{format} {version}")
    } else {
        fallback.to_owned()
    }
}

fn version_of<'a>(info: &About<'a>) -> Option<std::borrow::Cow<'a, str>> {
    info.get("version")
        .and_then(Part::string)
        .filter(|v| v.starts_with("v4"))
}

fn import_v4(
    db: &Db,
    banners: &BannerSet,
    info: &About<'_>,
    nicknames: &[Nickname],
    progress: &Progress,
    run: impl FnOnce(&mut FileReader<'_>, &mut FileWriter<'_>) -> Result<bool, AppError>,
) -> Result<ImportSummary, AppError> {
    let version = version_of(info).ok_or_else(|| {
        AppError::Format(
            "a file this large must be a UIGF v4 history. Nothing was changed. Export it again as UIGF v4.".into(),
        )
    })?;
    let mut reader = FileReader::new(db, banners, info, progress)?;
    reader.file.summary.format = format_name("UIGF", &version, "UIGF v4");
    let ((), undo) = db.write_file(nicknames, progress, |writer| {
        if !run(&mut reader, writer)? {
            return Err(AppError::NO_HISTORY);
        }
        Ok(())
    })?;
    reader.file.summary.safety_copy_id = undo;
    Ok(finished(reader.file.summary))
}

fn read_older<'a>(
    db: &'a Db,
    banners: &'a BannerSet,
    root: &Fields<'_, 6>,
    info: &About<'_>,
    progress: &'a Progress,
) -> Result<ReadFile<'a>, AppError> {
    let mut reader = FileReader::new(db, banners, info, progress)?;
    let found;
    let word = |key: &str| info.get(key).and_then(Part::string);
    if let Some(version) = word("srgf_version") {
        reader.file.summary.format = format_name("SRGF", &version, "SRGF");
        found = reader.account(Game::Hkrpg, info.text("uid"), &[(*info, root.get("list"))])?;
    } else if let Some(version) = word("uigf_version") {
        reader.file.summary.format = format_name("UIGF", &version, "UIGF");
        found = reader.account(Game::Hk4e, info.text("uid"), &[(*info, root.get("list"))])?;
    } else {
        return Err(AppError::UNSUPPORTED_HISTORY);
    }
    if !found {
        return Err(AppError::NO_HISTORY);
    }
    Ok(reader.file)
}

/// The time zone a file states; one that exists nowhere is as good as none.
pub fn stated_zone(meta: &About<'_>) -> Option<i32> {
    let hours = meta
        .get("timezone")
        .or_else(|| meta.get("region_time_zone"))?;
    hours
        .text("timezone")
        .parse()
        .ok()
        .filter(|h| clock::ZONES.contains(h))
}

/// The clock of the server an account is on: what the game said when it was downloaded, else the region in the UID.
/// The one an account from a file is saved with may be another, because a file can have its times on any clock.
pub fn server_zone(db: &Db, game: Game, uid: &str) -> Result<i32, AppError> {
    Ok(match db.timezone_of(game, uid)? {
        Some(zone) if db.knows_the_servers_clock(game, uid)? => zone,
        _ => game.server_zone(uid),
    })
}

/// What shows that the pulls of a file have the right time. More of the first is worth more than any of the second.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Agreement {
    /// Pulls whose time is that of the id the game gave them, or of the same pull among the saved ones.
    pub with_ids_and_saved: usize,
    /// Pulls that were made while their banner was open.
    pub with_banners: usize,
}

/// The saved history is indexed once, however many clocks and lists we try.
pub fn what_is_saved(game: Game, saved: Option<&SavedAccount>) -> Said<'_> {
    Said::new(
        game,
        saved.iter().flat_map(|saved| {
            saved.pulls.iter().map(|p| {
                let item = &saved.items[p.item];
                (p.time.as_str(), p.wish_type.as_str(), p.id.as_str(), item)
            })
        }),
    )
}

/// How much agrees when the times are on the clock of `owner`, and its server is on the clock of `of_the_server`.
pub fn agreement<'a>(
    names: &Names,
    said: &Said<'_>,
    banners: &BannerSet,
    owner: Owner<'_>,
    of_the_server: i32,
    pulls: impl Iterator<Item = &'a Pull> + Clone,
) -> Agreement {
    let agrees = |pull: &&Pull| {
        owner.is_of_the_hour(&pull.id, &pull.time)
            || said.agrees(
                &pull.time,
                pull,
                &names.describe(owner.game, pull, RankFrom::File),
            )
    };
    let with_ids_and_saved = pulls.clone().filter(agrees).count();
    let items: Vec<(&Pull, Item)> = pulls
        .map(|pull| (pull, names.describe(owner.game, pull, RankFrom::File)))
        .collect();
    let items = items.iter().map(|(pull, item)| (*pull, item));
    Agreement {
        with_ids_and_saved,
        with_banners: in_their_time(banners, owner, of_the_server, items),
    }
}

/// Keep the order of first appearance. Each account can have several entries, and each
/// entry still has its own settings and its own order within a ten-pull.
pub fn grouped<T>(entries: Vec<(String, T)>) -> Vec<(String, Vec<T>)> {
    let mut places = HashMap::new();
    let mut groups: Vec<(String, Vec<T>)> = Vec::new();
    for (uid, entry) in entries {
        let at = places.entry(uid.clone()).or_insert_with(|| {
            groups.push((uid, Vec::new()));
            groups.len() - 1
        });
        groups[*at].1.push(entry);
    }
    groups
}

type Entry<'a> = (About<'a>, Option<Part<'a>>);

/// The parts of an account that must follow a pull when all its lists are put in order.
#[derive(Default)]
struct Combined {
    zone: Option<i32>,
    rows: Vec<Row>,
    unordered: bool,
    older: bool,
    coverage: Vec<Stretch>,
    answers: Vec<Answer>,
    shows_the_servers_clock: bool,
}

struct Clocks<'a> {
    server: i32,
    saved: Option<i32>,
    said: Said<'a>,
}

struct FileReader<'a> {
    db: &'a Db,
    banners: &'a BannerSet,
    /// Written by Wishtory, which may know more about its pulls than the format has fields for.
    ours: bool,
    possible: Possible,
    file: ReadFile<'a>,
}

impl<'a> FileReader<'a> {
    fn new(
        db: &'a Db,
        banners: &'a BannerSet,
        info: &About<'_>,
        progress: &'a Progress,
    ) -> Result<Self, AppError> {
        Ok(Self {
            db,
            banners,
            ours: info.text("export_app") == APP_NAME,
            possible: Possible::new(&db.names(), db.newest_moment()?),
            file: ReadFile::new(progress),
        })
    }

    /// While the transaction is open, the writer can see its own changes. Look up the remarks
    /// then so neither the account nor the ids it added are held through the rest of the file.
    fn save_group(
        &mut self,
        writer: &mut FileWriter<'_>,
        game: Game,
        uid: String,
        entries: &[Entry<'_>],
    ) -> Result<(), AppError> {
        self.account(game, uid, entries)?;
        let Some(account) = self.file.accounts.pop() else {
            return Ok(());
        };
        let from = Head::of(&account);
        let saved = writer.save(account)?;
        self.file.progress.control.check()?;
        self.file.rows = 0;
        self.file.text = 0;
        let summary = &mut self.file.summary;
        summary.saved(&from.uid, &saved);
        let mut look = || -> Result<(), AppError> {
            let unknown = writer.items_without_rarity(game, &from.uid)?;
            summary.without_rarity(&unknown, &from.uid);
            if !saved.added.is_empty() {
                let account = writer.load(game, &from.uid)?;
                self.file.progress.control.check()?;
                say_what_nothing_shows(
                    self.db,
                    account,
                    self.banners,
                    &from,
                    &saved.added,
                    summary,
                );
            }
            Ok(())
        };
        if let Err(e) = look() {
            wlog!(Level::Warn, "import: could not read the remarks: {e}");
        }
        Ok(())
    }

    /// Read the entries for one UID together, retaining the settings of each list.
    fn account(
        &mut self,
        game: Game,
        uid: String,
        entries: &[Entry<'_>],
    ) -> Result<bool, AppError> {
        self.file.progress.control.check()?;
        // Versions before this rule saved accounts with other UIDs, and their backups must come back.
        if uid.is_empty() || (!is_uid(&uid) && !self.ours) {
            let mut skipped = 0;
            for (_, list) in entries {
                skipped += self.file.rows_of(*list)?.len();
            }
            if skipped == 0 && uid.is_empty() {
                return Ok(false);
            }
            self.file.summary.skipped += skipped;
            self.file.summary.warnings.push(format!(
                "{} for {} left out because the UID is missing or invalid. Check that it has 8 to 10 digits and export again.",
                super::pulls(skipped), game.display()
            ));
            return Ok(true);
        }
        let server = server_zone(self.db, game, &uid)?;
        let saved = self.db.timezone_of(game, &uid)?;
        let compare = saved.is_some_and(|zone| {
            zone != server
                || entries
                    .iter()
                    .any(|(meta, _)| stated_zone(meta).is_some_and(|z| z != zone))
        });
        let account = if compare {
            self.db.load(game, &uid)?
        } else {
            None
        };
        let history = Clocks {
            server,
            saved,
            said: what_is_saved(game, account.as_ref()),
        };
        let mut combined = Combined::default();
        let mut seen = HashSet::new();
        for (meta, list) in entries {
            let rows = self.file.rows_of(*list)?;
            // Only a whole identical entry is a repeat. Two rows inside it may be
            // two equal weapons from one ten-pull, even without distinct ids.
            if entries.len() > 1 && !seen.insert(*meta) {
                self.file.summary.leave_out(
                    rows.len(),
                    &uid,
                    "the file repeats the same account entry.",
                );
                continue;
            }
            self.entry(game, &uid, meta, &rows, &history, &mut combined)?;
        }
        if entries.len() > 1 {
            combined.rows.sort_by(|a, b| a.pull.time.cmp(&b.pull.time));
        }
        let places = |has: fn(&Row) -> bool| -> HashSet<usize> {
            let rows = combined.rows.iter().enumerate();
            rows.filter(|(_, row)| has(row)).map(|(at, _)| at).collect()
        };
        let worked_out = places(|row| row.note.rank_is_worked_out);
        let whole_ids = places(|row| row.note.id_is_whole);
        let maybe_twice = places(|row| row.note.maybe_twice);
        let proven = places(|row| row.note.is_proven);
        let known_channels = places(|row| row.note.channel_is_known);
        self.file.keep(
            FileAccount {
                account: AccountPulls {
                    game,
                    tz: combined.zone.unwrap_or(server),
                    uid,
                    pulls: combined.rows.into_iter().map(|row| row.pull).collect(),
                },
                is_ours: self.ours || combined.older,
                is_in_order: !combined.unordered,
                worked_out,
                whole_ids,
                maybe_twice,
                proven,
                known_channels,
                coverage: combined.coverage,
                answers: combined.answers,
                shows_the_servers_clock: combined.shows_the_servers_clock,
            },
            self.file.text_so_far(),
        );
        Ok(true)
    }

    fn entry(
        &mut self,
        game: Game,
        uid: &str,
        meta: &About<'_>,
        rows: &[Part<'_>],
        history: &Clocks<'_>,
        combined: &mut Combined,
    ) -> Result<(), AppError> {
        let names = self.db.names();
        if game == Game::Nap {
            // Zenless looks these up before the full rows are read.
            for row in rows {
                self.file.progress.control.check()?;
                row.fields(&["rank_type", "name", "item_id"]).checked()?;
            }
        }
        let stated = stated_zone(meta);
        let of_the_server = history.server;
        let file_zone = stated.unwrap_or(of_the_server);
        let saved_zone = history.saved;
        // The clock the times are on: the first of these, unless more pulls are right on another one.
        let mut clocks = vec![file_zone];
        for clock in saved_zone.into_iter().chain([of_the_server]) {
            if !clocks.contains(&clock) {
                clocks.push(clock);
            }
        }
        let mut reader = RowReader {
            game,
            uid,
            lang: meta.text("lang"),
            zone: file_zone,
            file_zone,
            names: &names,
            possible: self.possible,
            shifted_ranks: game == Game::Nap && ranks_are_shifted(rows, &names),
            is_ours: self.ours,
            is_older: self.ours && !coverage::is_stated(meta),
        };
        let mut best: Option<(Agreement, i32)> = None;
        // Only one reading at a time: a large one takes as much memory as the file.
        let (mut read, mut text) = (Rows::default(), self.file.text_so_far());
        let mut read_on = |reader: &mut RowReader<'_>, read: &mut Rows, clock: i32| {
            (reader.file_zone, reader.zone) =
                (clock, saved_zone.or(combined.zone).unwrap_or(clock));
            *read = Rows::default();
            text = self.file.text_so_far();
            *read = reader.read_all(rows, &mut text, self.file.progress)?;
            Ok::<(), AppError>(())
        };
        // What each clock has for it, in the order they are tried.
        let mut agreements = Vec::with_capacity(clocks.len());
        for clock in &clocks {
            read_on(&mut reader, &mut read, *clock)?;
            let right = if clocks.len() > 1 {
                let owner = Owner {
                    game,
                    uid,
                    zone: reader.zone,
                };
                let pulls = read.list.iter().map(|row| &row.pull);
                agreement(
                    &names,
                    &history.said,
                    self.banners,
                    owner,
                    of_the_server,
                    pulls,
                )
            } else {
                Agreement::default()
            };
            agreements.push(right);
            if best.as_ref().is_none_or(|(most, ..)| right > *most) {
                best = Some((right, *clock));
            }
        }
        let (right, clock) = best.unwrap_or_default();
        if reader.file_zone != clock {
            read_on(&mut reader, &mut read, clock)?;
        }
        let zone = reader.zone;
        // Two files contradict each other about one list of times, and the server is on one of the two clocks. Or a banner
        // was only open on that one. An id of the game that is right on the other clock is worth more than that.
        let on_the_saved = Owner {
            game,
            uid,
            zone: clock,
        };
        let of_the_servers_clock = clocks.iter().position(|other| *other == of_the_server);
        let by_banners = of_the_servers_clock.map_or(0, |at| agreements[at].with_banners);
        let shows_the_servers_clock = saved_zone == Some(clock)
            && clock != of_the_server
            && match by_banners.cmp(&right.with_banners) {
                Ordering::Greater => true,
                Ordering::Equal => stated == Some(of_the_server),
                Ordering::Less => false,
            }
            && !read
                .list
                .iter()
                .any(|row| on_the_saved.is_of_the_hour(&row.pull.id, &row.pull.time));
        // Nothing speaks for one clock more than for the others, and the file contradicts the UID.
        let nobody_knows = clock != of_the_server
            && right.with_ids_and_saved == 0
            && agreements.iter().all(|other| *other == right);
        if nobody_knows {
            self.file.summary.warnings.push(format!(
                "The file says its times are in UTC{clock:+}, but the server of UID {uid} is in UTC{of_the_server:+}, and nothing in the file shows which of the two is right. They were read as the file says. If your pulls look {} hours off, undo this import.",
                (clock - of_the_server).abs()
            ));
        }
        if stated.is_some_and(|stated| stated != clock) && !shows_the_servers_clock {
            self.file.summary.warnings.push(format!(
                "The file says its times are in UTC{file_zone:+}, but the pulls of UID {uid} show that they are in UTC{clock:+}. They were read that way."
            ));
        }
        let summary = &mut self.file.summary;
        summary.leave_out(
            read.unusable,
            uid,
            "no wish type, or a time that cannot be read or cannot be right.",
        );
        summary.not_yet(&read.not_yet, uid);
        // A file of an older version can hold a pull twice, as its history did. One that says for which times it is
        // complete comes from a version that keeps each once, except those of an item nobody knew yet.
        let coverage = coverage::read(meta, game, &reader);
        let has_ids_of_ours = || read.list.iter().any(|row| row.own_id);
        let is_older = reader.is_older || (coverage.is_none() && has_ids_of_ours());
        let owner = Owner { game, uid, zone };
        if is_older {
            let clocks = [clock, of_the_server, OF_MANY_TOOLS].map(|other| other + zone - clock);
            let copies = read.settle(&reader, owner, &clocks);
            summary.leave_out(
                copies.dropped,
                uid,
                "the file has them twice, as two sources had them. Each was saved once.",
            );
            summary.brought_back(copies.brought_back, uid);
        } else if self.ours {
            let copies = read.drop_copies_under_another_name(&reader, owner);
            summary.leave_out(
                copies,
                uid,
                "the file has them twice, under two names of an item nobody knew yet. Each was saved once.",
            );
        }
        // Keep notes on the rows until they are all on one clock and in their final order.
        self.file.text = text.0;
        if !read.list.is_empty()
            || coverage.as_ref().is_some_and(|c| !c.is_empty())
            || meta.get(coverage::ANSWERS).is_some()
        {
            combined.zone.get_or_insert(zone);
        }
        combined.older |= is_older;
        combined.unordered |= !read.is_in_order && read.list.len() > 1;
        combined.shows_the_servers_clock |= shows_the_servers_clock;
        if let Some(coverage) = coverage {
            combined.coverage.extend(coverage);
        }
        if self.ours {
            combined
                .answers
                .extend(coverage::read_answers(meta, &reader));
        }
        if combined.rows.is_empty() {
            combined.rows = read.list;
        } else {
            combined.rows.extend(read.list);
        }
        Ok(())
    }
}

/// The rows of one account, oldest first.
#[derive(Default)]
struct Rows {
    list: Vec<Row>,
    /// Whether the file shows that it has the pulls of one second in their order.
    is_in_order: bool,
    unusable: usize,
    /// The times of the pulls that are dated in the future.
    not_yet: Vec<String>,
}

struct Row {
    pull: Pull,
    /// Whether the id is one Wishtory made up.
    own_id: bool,
    spelled: Spelled,
    /// Whether it is certain which item it is.
    checked: Checked,
    /// What our own file says about it.
    note: Note,
}

impl Rows {
    /// Puts the rows of an older version in order and on one clock, each pull once.
    fn settle(&mut self, reader: &RowReader<'_>, owner: Owner<'_>, clocks: &[i32]) -> Copies {
        let rows = std::mem::take(&mut self.list);
        let rows = rows.into_iter().map(|row| OldRow {
            item: reader.item_of(&row),
            pull: row.pull,
            spelled: row.spelled,
            checked: row.checked,
            has_its_id: false,
            maybe_twice: false,
        });
        let (rows, copies) = settle(owner, clocks, rows.collect(), Joined::WhatIsSpelledAlike);
        self.list = rows
            .into_iter()
            .map(|row| Row {
                own_id: false,
                pull: row.pull,
                spelled: row.spelled,
                checked: row.checked,
                note: Note {
                    rank_is_worked_out: false, // no older version kept that
                    id_is_whole: row.has_its_id,
                    maybe_twice: row.maybe_twice,
                    is_proven: false,
                    channel_is_known: false,
                },
            })
            .collect();
        copies
    }

    /// The same for pulls that were saved under two names while nobody knew that they are one item. The history the
    /// file is from still had them, and the catalog has learned the item since.
    fn drop_copies_under_another_name(
        &mut self,
        reader: &RowReader<'_>,
        owner: Owner<'_>,
    ) -> usize {
        let form = Form::of(owner);
        let origin = |pull: &Pull| form.origin(&pull.id, &pull.gacha_type, &pull.time);
        // By second, pool and what the item is known as now.
        let mut places: HashMap<(&str, &str, String), Vec<usize>> = HashMap::new();
        let mut seconds: HashMap<(&str, &str), Vec<(&str, Origin)>> = HashMap::new();
        let mut unproven: HashSet<(&str, &str)> = HashSet::new();
        for (at, row) in self.list.iter().enumerate() {
            let pull = &row.pull;
            let pool = shared_wish_type(reader.game.as_str(), &pull.gacha_type);
            if row.note.maybe_twice {
                continue;
            }
            let item = reader.item_of(row);
            let of_the_second = seconds.entry((pull.time.as_str(), pool)).or_default();
            of_the_second.push((pull.id.as_str(), origin(pull)));
            if !row.note.is_proven {
                unproven.insert((pull.time.as_str(), pool));
            }
            if !item.item_id.is_empty() {
                let place = (pull.time.as_str(), pool, item.item_id);
                places.entry(place).or_default().push(at);
            }
        }
        let mut copies = vec![Twice::No; self.list.len()];
        for ((time, pool, _), rows) in places.into_iter().filter(|(_, rows)| rows.len() > 1) {
            let items: Vec<Item> = rows.iter().map(|at| self.list[*at].as_written()).collect();
            let compared: Vec<_> = rows
                .iter()
                .zip(&items)
                .map(|(at, item)| {
                    let row = &self.list[*at];
                    (origin(&row.pull), row.pull.id.as_str(), item)
                })
                .collect();
            let of_the_second = &seconds[&(time, pool)];
            let are_all_pulls = are_all_pulls(of_the_second) || !unproven.contains(&(time, pool));
            let others = of_the_second.len() - rows.len();
            let twice = copies_under_another_name(&compared, others, are_all_pulls);
            for (at, is_copy) in rows.iter().zip(twice) {
                copies[*at] = is_copy;
            }
        }
        for (row, twice) in self.list.iter_mut().zip(&copies) {
            row.note.maybe_twice |= *twice == Twice::Maybe;
        }
        let copies: Vec<bool> = copies.iter().map(|twice| *twice == Twice::Yes).collect();
        self.drop_all(&copies)
    }

    fn drop_all(&mut self, copies: &[bool]) -> usize {
        let before = self.list.len();
        let mut copies = copies.iter();
        self.list.retain(|_| copies.next() != Some(&true));
        before - self.list.len()
    }
}

impl Row {
    /// The item as the file calls it, whatever the catalog knows about it.
    fn as_written(&self) -> Item {
        let pull = &self.pull;
        Item {
            item_id: pull.item_id.clone(),
            name: pull.name.clone(),
            kind: pull.item_type.clone(),
            rank: pull.rank_type,
            rank_from: RankFrom::File,
            lang: pull.lang.clone(),
        }
    }
}

enum Unusable {
    NoTimeOrType,
    /// With the time, which has not come yet.
    NotYet(String),
}

pub struct RowReader<'a> {
    game: Game,
    uid: &'a str,
    lang: String,
    /// The clock the account is saved with.
    zone: i32,
    /// The clock the times of the file are read on.
    file_zone: i32,
    names: &'a Names,
    possible: Possible,
    /// Zenless ranks written as 2, 3 and 4 (B, A and S), as UIGF asks.
    shifted_ranks: bool,
    is_ours: bool,
    /// Whether the file is from a version of Wishtory before data version 6.
    is_older: bool,
}

impl RowReader<'_> {
    fn owner(&self) -> Owner<'_> {
        Owner {
            game: self.game,
            uid: self.uid,
            zone: self.zone,
        }
    }

    /// A time of the file, on the clock of the account. `None` when it cannot be read or cannot be right.
    pub fn time(&self, text: &str) -> Option<String> {
        self.time_of_a_pull(text).ok()
    }

    fn time_of_a_pull(&self, text: &str) -> Result<String, Unusable> {
        let time = clock::read_on(text, self.file_zone, self.zone).ok_or(Unusable::NoTimeOrType)?;
        match self.possible.check(&time) {
            Ok(()) => Ok(time),
            Err(Impossible::Never) => Err(Unusable::NoTimeOrType),
            Err(Impossible::NotYet) => Err(Unusable::NotYet(time)),
        }
    }

    fn item_of(&self, row: &Row) -> Item {
        self.names.describe(self.game, &row.pull, RankFrom::File)
    }

    fn read_all(
        &self,
        rows: &[Part<'_>],
        text: &mut TextCount,
        progress: &Progress,
    ) -> Result<Rows, AppError> {
        let mut read = Rows::default();
        for row in rows {
            progress.control.check()?;
            match self.read(&row.fields(&ROW).checked()?) {
                Ok(row) => {
                    text.count(&row.pull)?;
                    read.list.push(row);
                }
                Err(Unusable::NoTimeOrType) => read.unusable += 1,
                Err(Unusable::NotYet(time)) => read.not_yet.push(time),
            }
        }
        // Rows without an id are saved in the order of the file, and some tools write the newest first.
        let pulls = read.list.iter().map(|row| &row.pull);
        let times = pulls.map(|p| (p.gacha_type.as_str(), p.time.as_str()));
        let is_newest_first = is_newest_first(self.game, times);
        if is_newest_first == Some(true) {
            read.list.reverse();
        }
        read.is_in_order = is_newest_first.is_some();
        read.list.sort_by(|a, b| a.pull.time.cmp(&b.pull.time));
        Ok(read)
    }

    fn read(&self, row: &RowFields<'_>) -> Result<Row, Unusable> {
        let written = row.text("time");
        let time = self.time_of_a_pull(&written)?;
        let (wish_type, channel_is_known) = self.wish_type(row);
        if wish_type.is_empty() {
            return Err(Unusable::NoTimeOrType); // without a wish type no counter can count it
        }
        let id = row.text("id");
        // Made from the time as it is in the file, and from the one it is saved with from now on.
        let in_the_file = clock::read(&written, self.file_zone);
        let own_id =
            in_the_file.filter(|time| pull_id::is_own(&id, self.game, self.uid, &wish_type, time));
        let id = match &own_id {
            Some(from) => pull_id::moved(&id, self.owner(), &wish_type, from, &time),
            None => id,
        };
        let own_id = own_id.is_some();
        // Our own files say which key another tool gave an item that has no id of the game yet.
        let mut item_id = row.text("item_id");
        if item_id.is_empty() {
            item_id = row.text("wishtory_item_id");
        }
        let name = row.text("name");
        let stated: Option<u8> = row.text("rank_type").parse().ok();
        // Name, kind and rarity are optional in UIGF v4: the item id says them all.
        let rank_type = match stated {
            Some(rank) if self.shifted_ranks && (2..=4).contains(&rank) => rank + 1,
            Some(rank @ 1..=5) => rank,
            _ => {
                let kind = row.text("item_type");
                let known = self.names.find(self.game, &item_id, &name, 0, &kind);
                known.map_or(0, |item| item.rarity)
            }
        };
        // UIGF has one language for the whole account; ours and older files also have one for a pull.
        let lang = ["wishtory_lang", "lang"]
            .into_iter()
            .map(|key| row.text(key))
            .find(|lang| !lang.is_empty());
        let mut pull = Pull {
            id,
            game: self.game.as_str().into(),
            uid: self.uid.into(),
            gacha_type: wish_type,
            gacha_id: row.text("gacha_id"),
            item_id,
            name,
            item_type: row.text("item_type"),
            rank_type,
            time,
            lang: lang.map_or_else(|| self.lang.clone(), |lang| normalize_lang(&lang)),
            count: row.text("count").parse().unwrap_or(1),
        };
        let spelled = Spelled::of(&pull, stated.unwrap_or(rank_type));
        let checked = if self.is_older {
            check_the_number(self.names, self.game, &mut pull)
        } else {
            Checked::certain()
        };
        Ok(Row {
            pull,
            own_id,
            spelled,
            checked,
            note: Note {
                rank_is_worked_out: self.is_ours && row.text("wishtory_rank") == RANK_IS_WORKED_OUT,
                id_is_whole: self.is_ours && row.text("wishtory_id") == ID_IS_WHOLE,
                maybe_twice: self.is_ours && row.text("wishtory_pull") == MAYBE_TWICE,
                is_proven: self.is_ours && row.text("wishtory_pull") == IS_PROVEN,
                channel_is_known,
            },
        })
    }

    /// Also whether the game has named it, where a file can only say that for one of ours.
    fn wish_type(&self, row: &RowFields<'_>) -> (String, bool) {
        let stated = row.text("gacha_type");
        let stated = if stated.is_empty() {
            row.text("uigf_gacha_type")
        } else {
            stated
        };
        // UIGF lists only the ordinary Zenless channels, so Wishtory's own export reports a Rescreening or
        // Reverberation pull as 2 or 3 and keeps the real channel in a field of its own. The field also names the ordinary
        // channel where the game has. It is only believed when it agrees with the type next to it.
        let own = row.text("wishtory_gacha_type");
        let game = self.game.as_str();
        if is_rerun_gacha_type(game, &own)
            && shared_wish_type(game, &own) == shared_wish_type(game, &stated)
        {
            (own, false)
        } else {
            let is_named = own == stated && has_a_rerun_channel(self.game, &own);
            (stated, self.is_ours && is_named)
        }
    }
}

/// Whether a Zenless list counts its ranks as 2, 3, 4 (the game's own way, and UIGF's) or as 3, 4, 5 like the other
/// games. A 2 or a 5 settles it; without either, the items the catalog knows do.
fn ranks_are_shifted(rows: &[Part<'_>], names: &Names) -> bool {
    let ranks: Vec<(u8, Part<'_>)> = rows
        .iter()
        .filter_map(|row| {
            let rank = row.fields(&["rank_type"]).text("rank_type");
            Some((rank.parse().ok()?, *row))
        })
        .collect();
    if ranks.iter().any(|(rank, _)| *rank == 2) {
        return true;
    }
    if ranks.iter().any(|(rank, _)| *rank == 5) {
        return false;
    }
    let votes: i64 = ranks
        .iter()
        .filter_map(|(rank, row)| {
            let row = row.fields(&["item_id", "name", "item_type"]);
            let (id, name) = (row.text("item_id"), row.text("name"));
            let item = names.find(Game::Nap, &id, &name, 0, &row.text("item_type"))?;
            Some(match item.rarity.checked_sub(*rank)? {
                0 => -1,
                1 => 1,
                _ => 0,
            })
        })
        .sum();
    votes >= 0
}
