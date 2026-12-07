use pacha_core::js;
use pacha_core::text::{
    Format, clip, clip_end, ends_with_question, final_question, folder_of, last_sentence, one_line,
    truncate,
};
use pacha_core::time::{Millis, format_clock, format_duration};

fn well_formed(source: &str) -> Option<String> {
    js::parse(source)?.as_str().map(str::to_owned)
}

#[test]
fn one_line_turns_line_breaks_and_repeated_whitespace_into_a_single_space() {
    assert_eq!(one_line("a\n  b\tc  "), "a b c");
}

#[test]
fn truncate_leaves_a_short_text_untouched() {
    assert_eq!(truncate("abc", 4), "abc");
}

#[test]
fn truncate_cuts_to_the_requested_length_ellipsis_included() {
    assert_eq!(truncate("abcdefgh", 4), "abc…");
}

#[test]
fn truncate_prefers_to_cut_between_two_words() {
    assert_eq!(truncate("hello to the whole world", 12), "hello to…");
}

#[test]
fn truncate_never_leaves_half_an_emoji() {
    assert_eq!(truncate("abc😀def", 5), "abc…");
    assert_eq!(truncate("abc😀def", 6), "abc😀…");
    let long = format!("{}😀 rest of the text", "a".repeat(58));
    let cut = truncate(&long, 60);
    assert_eq!(cut, format!("{}…", "a".repeat(58)));
    assert!(!cut.contains('\u{fffd}'));
}

#[test]
fn clip_keeps_the_start_of_a_text_without_splitting_an_emoji() {
    assert_eq!(clip("ab😀", 4), "ab😀");
    assert_eq!(clip("ab😀", 3), "ab");
    assert_eq!(clip("ab😀", 2), "ab");
    assert_eq!(clip("abc", 10), "abc");
    assert_eq!(clip("abc", 0), "");
}

#[test]
fn clip_end_keeps_the_end_of_a_text_without_splitting_an_emoji() {
    assert_eq!(clip_end("😀ab", 4), "😀ab");
    assert_eq!(clip_end("😀ab", 3), "ab");
    assert_eq!(clip_end("abc", 10), "abc");
    assert_eq!(clip_end("abc", 0), "");
}

#[test]
fn well_formed_replaces_lone_emoji_halves_and_touches_nothing_else() {
    assert_eq!(
        well_formed(r#""a\uD83D\uDE00b""#),
        Some(String::from("a😀b"))
    );
    assert_eq!(
        well_formed(r#""a\uD83Db""#),
        Some(String::from("a\u{fffd}b"))
    );
    assert_eq!(
        well_formed(r#""a\uDE00b""#),
        Some(String::from("a\u{fffd}b"))
    );
    assert_eq!(
        well_formed(r#""end\uD83D""#),
        Some(String::from("end\u{fffd}"))
    );
    assert_eq!(
        well_formed(r#""\uDE00\uD83D""#),
        Some(String::from("\u{fffd}\u{fffd}"))
    );
    assert_eq!(well_formed(r#""""#), Some(String::new()));
}

#[test]
fn last_sentence_returns_the_last_sentence_of_a_message() {
    assert_eq!(
        last_sentence("I am done. Everything is green."),
        "Everything is green."
    );
}

#[test]
fn last_sentence_ignores_markup_and_trailing_blank_lines() {
    assert_eq!(
        last_sentence("Done.\n\n**Should I run the tests?**\n\n"),
        "Should I run the tests?"
    );
}

#[test]
fn last_sentence_does_not_split_on_the_dot_of_a_file_name() {
    assert_eq!(
        last_sentence("It is ready. I changed app.config.js and nothing else."),
        "I changed app.config.js and nothing else."
    );
}

#[test]
fn last_sentence_returns_an_empty_string_for_an_empty_message() {
    assert_eq!(last_sentence("  \n "), "");
}

#[test]
fn ends_with_question_recognizes_a_question_despite_markup() {
    assert!(ends_with_question("Shall we go on?"));
    assert!(ends_with_question("**Shall we go on?**  \n"));
    assert!(!ends_with_question("It is done."));
    assert!(!ends_with_question("Why? Because the test fails."));
}

#[test]
fn format_duration_speaks_in_minutes_hours_and_days() {
    let say = |ms: i64| format_duration(Millis(ms), &Format::default());
    assert_eq!(say(20 * 1000), "just now");
    assert_eq!(say(90 * 1000), "1 min");
    assert_eq!(say(59 * 60 * 1000), "59 min");
    assert_eq!(say(65 * 60 * 1000), "1 h 05");
    assert_eq!(say(26 * 3600 * 1000), "1 d 2 h");
    assert_eq!(say(3 * 24 * 3600 * 1000), "3 d");
}

#[test]
fn format_duration_treats_a_negative_duration_as_zero() {
    assert_eq!(
        format_duration(Millis(-5000), &Format::default()),
        "just now"
    );
}

#[test]
fn format_clock_gives_the_local_time_as_two_pairs_of_digits() {
    assert_eq!(format_clock(Millis(1_795_507_500_000), 0), "08:05");
    assert_eq!(format_clock(Millis(1_795_507_500_000), 60), "09:05");
    assert_eq!(format_clock(Millis(1_795_507_500_000), -300), "03:05");
    assert_eq!(format_clock(Millis(1_795_563_000_000), 60), "00:30");
}

#[test]
fn folder_of_returns_the_last_folder_of_a_path() {
    assert_eq!(folder_of("/home/x/Dev/test"), "test");
    assert_eq!(folder_of("/home/x/Dev/test/"), "test");
    assert_eq!(folder_of("/"), "/");
    assert_eq!(folder_of(""), "");
}

#[test]
fn folder_of_also_reads_a_windows_path() {
    assert_eq!(folder_of("C:\\Users\\x\\Dev\\shop"), "shop");
    assert_eq!(folder_of("C:\\Users\\x\\Dev\\shop\\"), "shop");
    assert_eq!(folder_of("c:/Users/x/Dev/shop"), "shop");
    assert_eq!(folder_of("\\\\server\\share\\project"), "project");
    assert_eq!(folder_of("C:\\"), "C:");
}

#[test]
fn folder_of_keeps_a_unix_folder_name_that_contains_a_backslash_whole() {
    assert_eq!(folder_of("/home/x/Dev/a\\b"), "a\\b");
}

#[test]
fn last_sentence_keeps_underscores_and_asterisks_inside_words() {
    assert_eq!(
        last_sentence("I renamed app_config to main_config."),
        "I renamed app_config to main_config."
    );
    assert_eq!(
        last_sentence("The pattern is **important**: src/*.js stays as is."),
        "The pattern is important: src/*.js stays as is."
    );
}

#[test]
fn final_question_finds_the_question_followed_by_a_list_of_choices() {
    let message = "It is ready.\n\nWhich option do you prefer?\n- A: migrate everything\n- B: migrate in batches";
    assert_eq!(final_question(message), "Which option do you prefer?");
    assert!(ends_with_question(message));
}

#[test]
fn final_question_finds_the_question_followed_by_a_parenthesis_or_a_code_block() {
    assert_eq!(
        final_question("Shall I run it?\n(it takes two minutes)"),
        "Shall I run it?"
    );
    assert_eq!(
        final_question("Shall I run this command?\n```\nnpm test\n```"),
        "Shall I run this command?"
    );
}

#[test]
fn final_question_skips_a_question_followed_by_a_real_answer() {
    assert_eq!(
        final_question("Why was it failing?\nBecause the cache was stale. It is fixed."),
        ""
    );
}

#[test]
fn last_sentence_keeps_names_written_between_backticks_as_they_are() {
    assert_eq!(
        last_sentence("I fixed `_boot` and `_pump` in controller.js."),
        "I fixed _boot and _pump in controller.js."
    );
    assert_eq!(
        last_sentence("The file `__init__.py` is ready."),
        "The file __init__.py is ready."
    );
}

#[test]
fn last_sentence_removes_the_bold_from_a_heading_followed_by_a_colon() {
    assert_eq!(
        last_sentence("**Next step:** run the tests?"),
        "Next step: run the tests?"
    );
}

#[test]
fn final_question_recognizes_a_question_followed_by_a_choice_in_parentheses_on_the_same_line_with_or_without_a_space_before_the_question_mark()
 {
    assert_eq!(
        final_question("Do you approve ? (yes/no)"),
        "Do you approve ?"
    );
    assert_eq!(
        final_question("It is ready. Do you approve? (y/n)"),
        "Do you approve?"
    );
}

#[test]
fn final_question_recognizes_the_question_of_a_message_cut_in_the_middle_of_a_code_block() {
    let tail = "const x = 1;\nconst y = 2;\n```\n\nShall I apply it?";
    assert_eq!(final_question(tail), "Shall I apply it?");
}
