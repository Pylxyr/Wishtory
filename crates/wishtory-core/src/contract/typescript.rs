//! Writes `src/lib/backend/types.gen.ts` from the Rust types. `npm run types:gen` runs [`write_the_contract`];
//! `npm run types:check`, and every run of the tests, compares the file with the types.

use crate::{
    about, analysis, app, catalog, cloud, contract, db, error, fetch, impact, insights, models,
    odds, ops::releases, uigf, update,
};
use std::{fmt::Write, path::Path};
use ts_rs::{Config, TS};

const HEAD: &str = "\
// The contract between the Rust core and the interface: every type a command takes or returns.
// Generated from the Rust types by `npm run types:gen`. Do not edit by hand: change the Rust type and run it again.
// CI runs `npm run types:check`, which fails when this file and the Rust types disagree.
";

fn add<T: TS>(config: &Config, out: &mut String) {
    let docs = T::docs().map_or_default(|docs| one_line(&docs) + "\n");
    write!(out, "{docs}export {}\n\n", laid_out(&T::decl(config))).unwrap();
}

/// `/** text */` on one line, from the three or more lines ts-rs writes.
fn one_line(comment: &str) -> String {
    let words: Vec<&str> = comment
        .trim()
        .trim_start_matches("/**")
        .trim_end_matches("*/")
        .lines()
        .map(|line| line.trim().trim_start_matches('*').trim())
        .filter(|line| !line.is_empty())
        .collect();
    format!("/** {} */", words.join(" "))
}

/// One field per line, so a changed field is a changed line. ts-rs writes a whole type on one.
fn laid_out(declaration: &str) -> String {
    let object = declaration.contains(" = { ");
    let mut out = String::new();
    let mut depth = 0;
    let mut rest = declaration;
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("/**") {
            let end = rest.find("*/").unwrap() + 2;
            write!(out, "  {}\n  ", one_line(&rest[..end])).unwrap();
            rest = rest[end..].trim_start();
            continue;
        }
        depth += i32::from("{[(<".contains(c)) - i32::from("}])>".contains(c));
        rest = &rest[c.len_utf8()..];
        if object && c == '}' && depth == 0 {
            out.truncate(out.trim_end().len());
            out.push_str("\n}");
            continue;
        }
        out.push(c);
        if object && depth == 1 && (c == '{' || c == ',') {
            rest = rest.trim_start();
            out.push('\n');
            if !rest.starts_with(['/', '}']) {
                out.push_str("  ");
            }
        }
    }
    out
}

macro_rules! contract {
    ($config:expr, $out:expr, $($title:literal: $($type:ty),+;)+) => {
        $(
            write!($out, "// ---- {} ----\n\n", $title).unwrap();
            $(add::<$type>($config, $out);)+
        )+
    };
}

fn contract() -> String {
    // Every number here is a count, a version or a time in seconds, far below what a JavaScript number holds exactly.
    let config = Config::new().with_large_int("number");
    let mut out = format!("{HEAD}\n");
    contract!(&config, &mut out,
        "Names": models::Game, models::Pool, analysis::Outcome, models::Kind;
        "Accounts and pity":
            models::Account, contract::PoolInfo, contract::GameMeta, insights::FiveStar, insights::FourStar,
            db::Missing, insights::Gap, insights::PoolPity, insights::PoolStars;
        "History": insights::HistoryItem, insights::HistoryBanner, insights::HistoryHole, insights::HistoryTable;
        "Insights":
            odds::Luck, insights::FeaturedRecord, insights::PoolInsight, insights::MonthCount, insights::OwnedItem,
            insights::Insights, insights::PullPlan;
        "Refresh": insights::Highlight, app::FetchSummary, fetch::RefreshProgress, app::RefreshEvent;
        "Game folders": models::GameInstall, models::DetectedPrefix, models::GameLocations;
        "Game catalog":
            contract::CatalogItem, contract::GameCatalog, contract::BannerEntry, contract::BannerList,
            contract::CheckStatus, releases::CatalogCheck, catalog::Severity, catalog::ChangeScope,
            contract::ChangeEntry, releases::WaitingRelease, catalog::Components, releases::CatalogStatus,
            impact::Shown, impact::Reason, impact::AffectedPull, impact::AccountImpact, releases::CatalogReview,
            releases::ApplyResult, contract::CatalogHistoryEntry;
        "Import, export, backup":
            uigf::ExportFormat, uigf::ExportSummary, app::ImportProgress, uigf::ImportSummary, cloud::CloudState, cloud::CloudStatus,
            cloud::CloudBackup, db::SafetyCopy, db::LastImport, db::UpgradeNotice;
        "App":
            about::Credit, about::CreditGroup, about::About, update::AppUpdate, contract::LogLevel,
            contract::LogEntry, error::ErrorCode, error::ApiError;
    );
    out.truncate(out.trim_end().len());
    out.push('\n');
    out
}

fn file() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/lib/backend/types.gen.ts")
}

#[test]
fn the_contract_matches_the_rust_types() {
    // A checkout on Windows may have other line ends.
    let saved = std::fs::read_to_string(file())
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        saved == contract(),
        "src/lib/backend/types.gen.ts is out of date. Run `npm run types:gen` and look at what changed."
    );
}

#[test]
#[ignore = "writes a file; run by `npm run types:gen`"]
fn write_the_contract() {
    std::fs::write(file(), contract()).unwrap();
}
