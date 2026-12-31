# Suite failure after updating from main

```
running 43 tests
test tc_019_the_map_links_to_the_lock_page_and_back ... FAILED
test tc_025_a_device_without_schedules_says_so ... ok
test tc_024_saved_schedules_are_listed_in_order_with_days_hours_and_state ... ok
test tc_018_each_device_entry_links_to_its_lock_page_and_keeps_its_map_link ... ok
test tc_025_removing_and_saving_the_last_schedule_shows_the_empty_list ... ok
test tc_026_edits_change_only_the_editor_until_saved ... ok
test tc_027_add_and_save_a_night_schedule ... ok
test tc_028_saving_replaces_the_whole_set_in_displayed_order_and_week_order ... ok
test tc_029_a_successful_save_reloads_the_lock_state_once ... ok
test tc_030_while_saving_the_button_is_disabled_and_a_new_save_replaces_the_indicator ... ok
test tc_031_a_schedule_with_start_equal_to_end_is_rejected_with_the_server_text ... ok
test tc_031_a_schedule_without_days_is_rejected_with_the_server_text ... ok
test tc_033_both_manual_buttons_are_always_usable ... ok
test tc_034_while_an_order_is_sent_both_buttons_are_disabled ... ok
test tc_035_a_lock_for_a_disconnected_device_is_pending_and_changes_the_desired_state ... ok
test tc_036_a_lock_for_a_connected_device_is_sent ... ok
test tc_037_an_existing_pending_lock_is_shown_as_a_new_one ... ok
test tc_032_other_save_failures_keep_the_edits_and_enable_the_button ... ok
test tc_039_a_manual_lock_shows_locked_manual_and_its_time ... ok
test tc_039_a_schedule_unlock_shows_normal_by_schedule_and_its_time ... ok
test tc_040_a_device_that_never_confirmed_shows_normal_without_origin_or_time ... ok
test tc_038_a_failed_order_says_so_and_keeps_the_state ... ok
test tc_041_state_and_desired_are_both_shown_when_they_differ ... ok
test tc_042_equal_state_and_desired_is_applied_even_after_an_error ... ok
test tc_044_an_error_ack_is_policy_not_applied ... ok
test tc_043_a_pending_or_sent_lock_is_policy_pending ... ok
test tc_045_a_difference_without_lock_command_is_policy_pending ... ok
test tc_048_a_legacy_ok_command_shows_no_ack_time_and_no_missing_ack ... ok
test tc_049_no_lock_command_says_so ... ok
test tc_046_a_pending_then_sent_lock_shows_its_type_reason_state_time_and_no_ack ... ok
test tc_047_an_acked_schedule_unlock_shows_its_ack_time_and_result ... ok
test tc_050_a_manual_lock_confirmed_by_the_device_shows_up_without_reload ... ok
test tc_051_the_state_is_requested_again_every_ten_seconds ... ok
test tc_052_a_refresh_keeps_edits_indicators_and_messages ... ok
test tc_053_a_hidden_tab_does_not_poll_and_a_visible_one_refreshes_at_once ... ok
test tc_055_a_missing_device_is_not_polled ... ok
test tc_056_each_load_shows_its_own_loading_indicator ... ok
test tc_057_a_failed_schedule_load_hides_the_editor_and_keeps_the_rest ... ok
test tc_054_a_failed_refresh_keeps_the_last_state_until_the_next_success ... ok
test tc_058_a_failed_first_state_load_shows_no_state_and_keeps_the_rest ... ok
test tc_059_an_unknown_device_shows_only_that_it_does_not_exist ... ok
test tc_060_list_lock_map_and_lock_again_with_the_keyboard ... ok
test tc_061_a_narrow_screen_keeps_every_control_without_horizontal_scroll ... ok

failures:

---- tc_019_the_map_links_to_the_lock_page_and_back stdout ----

thread 'tc_019_the_map_links_to_the_lock_page_and_back' (479362) panicked at tests/browser/mod.rs:1170:21:
requests never finished: {"479511.12", "479511.13", "479511.11"}
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tc_019_the_map_links_to_the_lock_page_and_back

test result: FAILED. 42 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 79.56s

error: test failed, to rerun pass `--test lock_panel_browser`
```
