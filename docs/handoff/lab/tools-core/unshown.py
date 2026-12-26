import re,subprocess,sys,json
sys.stdout.reconfigure(encoding='utf-8')
names='''a_list_that_ends_above_a_pull_it_must_have_is_read_again a_list_that_ends_where_the_server_has_forgotten_the_rest_is_complete a_list_that_stays_too_short_is_saved_and_not_called_complete a_page_that_is_too_short_is_not_the_end_of_the_list a_record_of_nobody_or_of_somebody_else_does_not_decide_whose_history_it_is a_silence_longer_than_pulls_are_kept_ends_what_a_source_shows a_stretch_ends_when_the_server_was_asked_and_not_later a_warp_that_is_kept_longer_shows_nothing_about_the_others a_wish_that_was_read_in_part_is_known_from_there_on an_answer_without_a_history_is_told_in_whole_sentences star_rail_keeps_a_warp_for_a_year_so_an_empty_list_proves_as_much the_date_of_an_answer_is_read_and_nothing_else what_came_before_a_wish_broke_off_is_saved
a_name_nobody_knows_makes_no_other_pull_a_copy a_new_item_is_found_in_its_place_when_the_pull_before_it_is_missing a_new_item_with_two_names_can_hide_that_a_pull_is_missing a_new_item_with_two_names_hides_no_pull_that_another_place_shows a_pull_that_may_be_there_twice_becomes_one_when_a_source_has_more_of_it a_pull_that_may_be_there_twice_is_shown_and_not_counted a_rounded_id_that_two_rows_have_does_not_make_a_second_pull_of_them a_ten_pull_in_an_unknown_order_says_only_what_holds_for_every_order a_ten_pull_that_two_sources_complete_has_no_order_until_one_has_it_whole a_ten_pull_with_a_hole_at_the_very_beginning_is_no_empty_counter a_ten_pull_with_a_hole_says_that_pulls_are_missing of_a_second_with_more_rows_than_pulls_ten_count of_two_items_in_another_order_nobody_knows_which_is_there_twice the_place_of_a_pull_between_equal_ones_is_not_known two_names_that_can_be_one_item_give_up_no_pull two_sources_with_a_hole_each_keep_what_can_be_two_pulls whoever_has_the_whole_ten_pull_says_what_was_there_twice
a_counter_says_up_to_when_it_knows_its_wish a_plan_starts_from_what_is_proven_when_pulls_are_missing
a_hole_found_late_takes_back_what_it_may_have_changed a_hole_somewhere_behind_a_star_leaves_what_was_before_it a_record_has_only_tosses_of_which_both_ends_were_possible a_ten_pull_in_an_unknown_order_counts_with_the_likely_place_of_its_star an_average_player_gets_an_average_luck_whatever_the_history_begins_with several_parts_count_by_their_length ten_three_stars_in_a_row_show_that_pulls_are_missing the_average_and_the_record_of_all_players_are_the_published_ones the_average_is_right_for_every_number_of_pulls the_last_star_of_a_ten_pull_is_where_the_chances_put_it whole_runs_count_as_they_are_and_an_open_one_as_long_as_it_will_be
a_pull_that_only_one_of_two_ways_to_read_the_rows_has_stays_with_a_mark a_row_with_the_name_of_one_pull_and_the_number_of_another_shows_both
the_one_file_has_the_whole_history_once_the_app_has_ended
a_pull_of_which_nobody_knows_the_rarity_ends_what_the_counters_know a_rarity_nobody_can_read_is_said_and_is_no_three_star a_rarity_that_one_pull_of_an_item_shows_counts_for_the_others a_record_without_a_readable_rarity_is_saved_without_one one_pull_of_unknown_rarity_leaves_a_ten_pull_in_no_order_open'''.split()
A='D:/wishtory-wt/core/e2e/out/'
R=open('D:/Wishtory/docs/handoff/reports/core.md',encoding='utf-8').read()
flag=open(A+'red-flag.txt',encoding='utf-8',errors='replace').read()
# failing runs in the transcript: a tool result with "test x::name ... FAILED" or "x::name' (n) panicked"
T='C:/Users/Pylxyr/.claude/projects/D--Wishtory/b4b3239b-3c11-4b51-9794-bc449ba7d3cb/subagents/agent-a4d11ab73750f767b.jsonl'
first={}
for i,l in enumerate(open(T,encoding='utf-8')):
    d=json.loads(l)
    if not d.get('timestamp'): continue
    c=(d.get('message') or {}).get('content')
    if not isinstance(c,list): continue
    for x in c:
        if x.get('type')!='tool_result': continue
        y=x.get('content'); t=y if isinstance(y,str) else ' '.join(z.get('text','') for z in y or [])
        for m in re.finditer(r"(\w{12,}) \.\.\. FAILED|(\w{12,})' \(\d+\) panicked at|RED (\w{12,}) \||noticed by ([a-z_0-9, ]+)",t):
            for n in re.findall(r'\w{12,}',' '.join(g for g in m.groups() if g)):
                kind='rule' if m[4] else 'run'
                first.setdefault((n,kind),(i,d['timestamp'][11:16]))
for n in names:
    print(f"{n[:75]:76} report {'yes' if n in R else '-':4} flag {'yes' if n in flag else '-':4} failed run {first.get((n,'run'),'-')}  rule out {first.get((n,'rule'),'-')}")
