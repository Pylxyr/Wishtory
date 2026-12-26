"""Breaks one rule at a time and says which tests notice."""
import subprocess, sys, os, re
ROOT = "D:/wishtory-wt/review-core/"; C = ROOT + "crates/wishtory-core/src/"
CASES = [
 ("B10 an unknown guarantee is planned as certain", "insights.rs", "run.guaranteed == Some(true)),", "run.guaranteed != Some(false)),"),
 ("B10 a cancel does nothing", "fetch.rs", """    cancel
        .run_until_cancelled(read_all(server, game, link, report, known))
        .await
        .unwrap_or(Err(AppError::Cancelled))""", """    let _ = cancel;
    read_all(server, game, link, report, known).await"""),
 ("B5 banner times leave unconverted", "banners.rs", "Some((window.start - here, window.end - here))", "Some((window.start, window.end - here))"),
 ("B5 start of a version as server time", "banners.rs", """        } else if global("11:00:00", &entry.start) {
            start + from_utc8(zone)""", """        } else if global("11:00:00", &entry.start) {
            start"""),
 ("B6 what fits nowhere is featured", "banners.rs", "(banner.is_none() && live.is_empty()).then_some(false)", "Some(false)"),
 ("B6 unknown item is featured", "banners.rs", """        if pull.item_id.is_empty() {
            return None;
        }""", ""),
 ("B7 luck from the first saved pull", "analysis.rs", """            at_least: true,
            four_at_least: true,
            since_known: None,""", """            at_least: true,
            four_at_least: true,
            since_known: Some(Whole::default()),"""),
 ("B7 the first 5 star counts", "analysis.rs", "unknown => *unknown = Some(Whole::default()),", "unknown => *unknown = Some(Whole { pulls: 0, fives: 1 }),"),
 ("B12 plan at_least forgotten", "insights.rs", "            at_least: run.at_least,\n            incomplete: run.is_broken(),", "            at_least: false,\n            incomplete: run.is_broken(),"),
 ("B12 pity at_least forgotten", "insights.rs", "                at_least: run.at_least,\n                hard_pity", "                at_least: false,\n                hard_pity"),
 ("B13 plan guarantee false when unknown", "insights.rs", "            guaranteed: run.guaranteed,\n            cdf", "            guaranteed: Some(run.guaranteed == Some(true)),\n            cdf"),
 ("B14 a second refresh is let in", "app/running.rs", "if state.running.is_some() {", "if false {"),
 ("B16 an empty wish is never owed", "analysis.rs", "if start.is_followed_to(first, &self.covered.stretches) {", "if first.is_none() || start.is_followed_to(first, &self.covered.stretches) {"),
 ("B17 any oldest pull", "analysis.rs", "at.filter(|_| pool == Pool::Beginner)", "at.filter(|_| true)"),
 ("B17 a later beginner pull", "analysis.rs", "let oldest = pools.first().and_then(|pool| Some(((*pool)?, times[0])));", "let oldest = (0..pools.len()).find(|i| pools[*i] == Some(Pool::Beginner)).map(|_| (Pool::Beginner, times[0]));"),
 ("B21 seven copies", "insights.rs", "let most_copies = if ends { 1 } else { MOST_COPIES };", "let most_copies = MOST_COPIES;"),
 ("B21 planned when over", "insights.rs", "if ends && run.is_over() {", "if false {"),
 ("B22 Radiance on the old clock", "odds.rs", "at - i64::from(zone - 8) * 3600 < until", "at < until"),
 ("x a gap of a record is not saved", "db/coverage.rs", "let ends = gaps.iter()", "gaps.clear();\n        let ends = gaps.iter()"),
 ("x an empty list says nothing", "db/coverage.rs", "let whole = download.marks.keys().chain(&download.empty);", "let whole = download.marks.keys().chain(&[] as &[String]);"),
 ("x KEPT is a year", "db/coverage.rs", "180 * 86_400", "365 * 86_400"),
 ("x the reach of any wish is not used", "db/coverage.rs", "oldest.min(now - KEPT)", "(now - KEPT).max(oldest.min(now - KEPT))"),
 ("x the run without a 4 star is not looked at", "analysis.rs", "if self.four_pity >= LONGEST_FOUR_RUN || ", "if "),
 ("x the 4 star run may be 11 only", "analysis.rs", "LONGEST_FOUR_RUN: u32 = 12", "LONGEST_FOUR_RUN: u32 = 11"),
 ("x a run above the certain pull stays", "analysis.rs", "self.pity + u32::from(rank != 5) >= odds.hard", "self.pity >= odds.hard + 5"),
 ("x a download with a skipped record moves the mark", "fetch.rs", "Some(id) if read.skipped == 0 =>", "Some(id) =>"),
 ("x a wish that failed counts as empty", "fetch.rs", "source.say(&step, \"could not be read\", 0);", "source.say(&step, \"could not be read\", 0);\n                empty.push(channel.to_owned());"),
 ("x the redirect follows", "fetch.rs", ".redirect(reqwest::redirect::Policy::none())", ""),
 ("x the url stays in an error", "error.rs", "e.without_url().to_string()", "e.to_string()"),
 ("x broken run planned from its counter", "insights.rs", "let pity = if run.is_broken() { 0 } else { run.pity };", "let pity = run.pity;"),
]
only = sys.argv[1:] ; env = dict(os.environ, CARGO_TARGET_DIR=ROOT + "target")
for name, file, old, new in CASES:
    if only and not any(name.startswith(o) for o in only): continue
    path = C + file; text = open(path, encoding="utf-8", newline="").read(); crlf = "\r\n" in text
    a, b = (old.replace("\n", "\r\n"), new.replace("\n", "\r\n")) if crlf else (old, new)
    if text.count(a) != 1: print(name, "-- NOT APPLIED", text.count(a), flush=True); continue
    open(path, "w", encoding="utf-8", newline="").write(text.replace(a, b))
    try:
        r = subprocess.run(["cargo", "test", "-j", "4", "--locked", "-p", "wishtory-core", "--lib", "--", "--skip", "random", "--skip", "safety", "--skip", "cloud"], cwd=ROOT, env=env, capture_output=True, text=True, encoding="utf-8", errors="replace")
        failed = re.findall(r"^test (\S+) \.\.\. FAILED", r.stdout, re.M)
        res = re.findall(r"test result: .*", r.stdout)
        print(name, "->", failed or ("NOBODY NOTICES " + str(res) if res else "DOES NOT BUILD " + "\n".join(l for l in r.stderr.splitlines() if l.startswith("error"))[:300]), flush=True)
    finally:
        open(path, "w", encoding="utf-8", newline="").write(text)
