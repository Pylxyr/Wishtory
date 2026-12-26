"""Breaks one rule after the other and checks that the named tests notice. usage: undo.py [names...]"""
import subprocess, sys, os, re
SRC='crates/wishtory-core/src/'
M=[
('A1','uigf/import.rs','        if !self.list.iter().any(|row| row.own_id) {\n            return 0;','        if true {\n            return 0;',['a_file_of_an_older_version_that_has_every_pull_twice_adds_each_once']),
('A2-restore','db/safety.rs','Err(_) if is_sound(conn) == Some(false) =>','Err(_) if false =>',['a_damaged_history_is_replaced_by_a_safety_copy_and_kept_beside_them']),
('A3','db/merge_file.rs','''                || (one_item
                    && row.second.1 == second.1
                    && (saved.source.is_official() || row.second == second));''','''                || true;''',['uigf::tests']),
('A3-own','uigf/import.rs','            if row.own_id {\n                row.pull.id.clear();','            if false {\n                row.pull.id.clear();',['a_paimon_file_read_again','a_file_of_an_older_version','uigf::tests']),
('A3-both','uigf/import.rs','            if row.own_id {\n                row.pull.id.clear();','            if false {\n                row.pull.id.clear();',['a_paimon_file_read_again'],),
('B2','odds.rs','=> (featured / 2.0, 0.5),','=> (featured, 1.0),',['a_plan_for_a_genshin_weapon']),
('B9','fetch.rs','let detail = source.link.quote(&body.message);','let detail = Some(body.message.clone());',['the_servers_words_are_shown','an_error_that_repeats_the_key']),
('A13','pull_id.rs','        (Some(number), _) => (false, number, id),','        (Some(number), _) => (false, u64::min(number, 0), id),',['an_upgrade_keeps_the_order_of_rows','old_ids_are_ordered']),
('A4','db/mod.rs','        if taken_away {','        if taken_away && false {',['a_download_is_not_saved_when_its_history_was_taken_away_meanwhile','taking_the_history_away_ends_a_refresh']),
('A5','db/merge_file.rs','if self.are_rounded || row.second != known.second || !one_item {','if false {',['rows_that_share_an_id_or_have_none_are_all_saved_and_only_once']),
('A6','identity.rs','        if !item.guessed {','        if true {',['a_rarity_only_a_file_said_is_corrected_and_the_one_the_game_said_stays']),
('A6-pair','identity.rs','        if !item.guessed {','        if false {',['a_rarity_only_a_file_said_is_corrected_and_the_one_the_game_said_stays']),
('A7','db/items.rs','let copies = settle(&tx, &saved)?;','let copies = if false { settle(&tx, &saved)? } else { 0 };',['a_pull_saved_under_two_names_is_kept_once_when_the_catalog_learns_that_they_are_one_item']),
('A7-stamp','db/items.rs','                    merge::raise_revision(tx, row.account)?;\n','',['an_account_that_loses_a_second_copy_to_a_new_name_is_worked_out_again']),
('A8','identity.rs',"if item_id.bytes().all(|b| b == b'0') {",'if item_id.is_empty() {',['an_item_number_of_zero_is_none_and_the_name_counts']),
('A9-file','uigf/import.rs','.is_none_or(|(most, ..)| right > *most)','.is_none()',['the_times_of_a_file_are_on_the_clock_its_pulls_show_else_on_the_one_it_states']),
('A9-first-download','db/merge.rs','            move_to_the_servers_clock(tx, names, account, zone, block)?;\n','            if false { move_to_the_servers_clock(tx, names, account, zone, block)?; }\n',['the_times_of_a_file_are_on_the_clock_its_pulls_show_else_on_the_one_it_states']),
('A9-ids','pull_id.rs','        begins_like_the_games(id, time, self.zone)\n            && begin_of(id)','        false && begins_like_the_games(id, time, self.zone)\n            && begin_of(id)',['the_times_of_a_file_are_on_the_clock_its_pulls_show_else_on_the_one_it_states']),
('A9-third-clock','uigf/import.rs','for clock in saved_zone.into_iter().chain([of_the_server]) {','for clock in [saved_zone.unwrap_or(of_the_server)] {',['the_times_of_a_file_are_on_the_clock_its_pulls_show_else_on_the_one_it_states']),
('A10','db/merge_file.rs','    merge.refuse_what_the_game_rules_out();\n','    if false { merge.refuse_what_the_game_rules_out(); }\n',['a_file_cannot_add_a_copy_the_games_complete_list_does_not_have']),
('A12','db/safety.rs','    let working = folder.join(RESTORING);\n    remove_unfinished(&working);','    let working = folder.join(RESTORING);',['what_a_run_that_was_cut_short_left_behind_is_in_nobodys_way']),
('A14-time','uigf/mod.rs','''    time >= "2020-01-01 00:00:00" && clock::parse(time).is_some_and(|at| at <= latest)''','''    time >= "" && (true || clock::parse(time).is_some_and(|at| at <= latest))''',['a_time_that_cannot_be_right_is_left_out_and_an_id_that_cannot_is_replaced']),
('A14-id','db/merge_file.rs','id: if pull_id::is_usable(&pull.id) {','id: if !pull.id.is_empty() {',['a_time_that_cannot_be_right_is_left_out_and_an_id_that_cannot_is_replaced']),
('A16','db/safety.rs','        && let Some(same) = already_copied(conn, folder)\n','        && let Some(same) = already_copied(conn, folder).filter(|_| false)\n',['an_upgrade_that_was_cut_short_does_not_fill_the_disk_with_copies']),
('A17','db/mod.rs','''                account,
                revision,
                generation,
            },
            game,''','''                account,
                revision,
                generation: self.generation().max(generation),
            },
            game,''',['a_history_read_while_a_copy_is_brought_back_is_not_taken_for_the_new_one']),
('A19','uigf/paimon.rs','                summary.left_out += 1;\n','',['an_item_paimon_moe_cannot_name_does_not_stop_the_export']),
('A20-damaged','db/safety.rs','    if is_sound(&copy) != Some(true) {','    if false {',['a_damaged_copy_is_refused_and_nothing_changes']),
('A20-start','db/mod.rs','        items::identify(&mut conn, &names)?;\n        let mut readers','        let mut readers',['an_item_the_catalog_learned_between_two_starts_is_identified_at_the_next']),
('B20-names','db/mod.rs','''        *self.names.write().unwrap_or_else(PoisonError::into_inner) = names.clone();
        items::identify(&mut conn, &names)''','''        let count = items::identify(&mut conn, &names);
        drop(conn);
        *self.names.write().unwrap_or_else(PoisonError::into_inner) = names;
        count''',['a_pull_that_comes_in_while_the_catalog_changes_is_known_afterwards']),
('B20-save','db/mod.rs','''        let names = self.names();
        let tx = conn.transaction()?;
        let saved = merge::save_download''','''        let names = early;
        let tx = conn.transaction()?;
        let saved = merge::save_download''',['a_pull_that_comes_in_while_the_catalog_changes_is_known_afterwards'],('''        let mut conn = self.conn();
        let account = &download.account;''','''        let early = self.names();
        let mut conn = self.conn();
        let account = &download.account;''')),
('B20-file','db/mod.rs','''        let mut conn = self.conn();
        let names = self.names();
        let tx''','''        let names = self.names();
        let mut conn = self.conn();
        let tx''',['a_pull_that_comes_in_while_the_catalog_changes_is_known_afterwards']),
('B20-restore','db/mod.rs','''        let mut conn = self.conn();
        let names = self.names();
        let restored''','''        let names = self.names();
        let mut conn = self.conn();
        let restored''',['a_pull_that_comes_in_while_the_catalog_changes_is_known_afterwards']),
('gap-between-sources','analysis.rs','if self.covered.crosses_a_gap(at) && self.total > 0 {','if self.covered.crosses_a_gap(at) && false {',['a_counter_does_not_run_across_the_time_between_two_sources','two_refreshes_further_apart_than_the_server_remembers_leave_a_gap','a_record_nobody_can_read_leaves_a_gap_in_its_own_place_only']),
('gap-at-the-end','analysis.rs','} else if self.covered.goes_on() && !self.is_over() {','} else if false {',['a_gap_counts_when_the_game']),
('gap-empty-wish','analysis.rs','                stretch.from <= start && moment','                true || stretch.from <= start && moment',['a_wish_without_a_pull_is_only_empty_while_no_time_is_missing']),
('O1','db/safety.rs','''                restores += 1;
                restores == 1''','''                others += 1;
                others <= KEEP''',['bringing_a_copy_back_pushes_no_other_out','a_copy_made_before_a_restore']),
('O1-same','db/safety.rs','    if unchanged_since_restored(conn, folder) {','    if false {',['bringing_a_copy_back_pushes_no_other_out','a_changed_history_is_copied']),
('O1-most','db/safety.rs','pulls.is_none_or(|pulls| pulls > most)','pulls.is_none_or(|_| false)',['a_copy_stays_while_it_holds_more_than_every_newer_one']),
('clock-meanwhile','db/merge_file.rs','Some((_, zone)) if zone != file.tz => {','Some((_, zone)) if zone != file.tz && false => {',['a_file_read_before_the_game_named_its_clock_is_moved_to_it']),
('one-step','db/safety.rs','    items::identify(&mut copy, names)?;\n','',['a_copy_is_brought_back_whole_in_one_step']),
('one-step-note','db/safety.rs','    note_restored(&copy, id)?;\n','    if false { note_restored(&copy, id)?; }\n',['a_copy_is_brought_back_whole_in_one_step','bringing_a_copy_back_pushes_no_other_out']),
('B1','insights.rs','let pity = if run.is_broken() { 0 } else { run.pity };','let pity = run.pity;',['a_plan_promises_nothing_when_pulls_are_missing']),
('B6','analysis.rs','(false, None) => None,','(false, None) => Some(Outcome::Win),',['analysis::tests']),
('B10-guarantee','insights.rs','run.guaranteed == Some(true)','run.guaranteed != Some(false)',['a_plan']),
('B10-cancel','fetch.rs','''    cancel
        .run_until_cancelled(read_all(server, game, link, report, known))
        .await
        .unwrap_or(Err(AppError::Cancelled))''','''    let _ = cancel;
    read_all(server, game, link, report, known).await''',['a_download_can_be_stopped_while_it_runs']),
('B10-versions','app/analyses.rs','&& known.versions == versions','',['newer_game_data_is_used_at_once']),
('B10-end','banners.rs','''        end: if global("10:59:59", &entry.end) {''','''        end: if false {''',['banner']),
('B11','fetch.rs','                if no_use {\n','                if no_use || true {\n',['a_wish_that_fails_does_not_keep_the_others_out']),
('B15','app/running.rs','if recent(state.early_cancel.take()) {','if false {',['a_cancel_that_overtakes_its_refresh_stops_it']),
('tool-id-over-game','db/merge_file.rs','self.with_ids_of_a_tool.contains(&row.second) && self.has_a_made_up_id(saved)','self.with_ids_of_a_tool.contains(&row.second) && !self.has_the_games_id(saved)',['an_id_of_the_game_that_looks_rounded_is_not_replaced']),
('rounded-other-days','db/merge_file.rs','self.with_real_ids.contains(&row.second)\n            && self.owner.began','!self.are_rounded\n            && self.owner.began',['a_rounded_id_among_whole_ones']),
('looks-rounded','db/merge_file.rs','            && self.owner.began_as_the_games(row.id, wish_type, time)','            && self.owner.got_from_the_game(row.id, wish_type, time)',['an_id_of_the_game_that_happens_to_look']),
('two-tools','db/merge_file.rs','    merge.choose_the_ids_of_each_second();','    if false { merge.choose_the_ids_of_each_second(); }',['a_ten_pull_two_tools_have_numbered']),
('pool-order','uigf/mod.rs','(of_wishes, of_pools) < (0, 0)','of_wishes < 0',['two_wishes_of_one_pool_show']),
('rounded','db/merge_file.rs','if self.are_rounded || row','if row',['two_of_one_weapon_under_one_rounded_id_are_two_pulls']),
('falling','db/merge_file.rs','        merge.pools_with_falling_ids()\n','        HashSet::new()\n',['ids_that_fall_while_time_goes_on_do_not_turn_a_ten_pull_around']),
]
def run(names):
    r=subprocess.run(['bash','e2e/out/t.sh',*names],capture_output=True,text=True,encoding='utf-8',errors='replace')
    return r.stdout+r.stderr
want=sys.argv[1:]
for name,path,old,new,tests,*more in M:
    if old is None or (want and name not in want): continue
    p=SRC+path
    s=open(p,encoding='utf-8',newline='').read()
    if s.count(old)!=1:
        print(f'{name}: {s.count(old)} places',flush=True); continue
    try:
        t=s.replace(old,new)
        for a,b in more:
            assert t.count(a)==1
            t=t.replace(a,b)
        open(p,'w',encoding='utf-8',newline='').write(t)
        out=run(tests)
    finally:
        open(p,'w',encoding='utf-8',newline='').write(s)
    failed=re.findall(r'^test (\S+) \.\.\. FAILED',out,re.M)
    ok=re.findall(r'^test (\S+) \.\.\. ok',out,re.M)
    err=re.findall(r'^error(?:\[.*?\])?: .*',out,re.M)
    why=re.findall(r'(panicked at .*\n(?:.*\n){0,3})',out)
    verdict='NOTICED' if failed else ('DOES NOT BUILD '+str(err[:2]) if not ok else 'NOT NOTICED')
    print(f'{name}: {verdict} | failed: {[f.split("::")[-1] for f in failed]} | still ok: {[f.split("::")[-1] for f in ok]}',flush=True)
