use pacha_core::basics;
use pacha_core::text::{
    Format, fill, final_question, folder_of, last_sentence, one_line, truncate, visible,
    visible_again, written_out,
};
use pacha_core::time::{Millis, format_clock, format_duration};
use serde_json::json;

fn well_formed(source: &str) -> Option<String> {
    basics::parse(source)?.as_str().map(str::to_owned)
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
fn head_keeps_the_start_of_a_text_without_splitting_an_emoji() {
    assert_eq!(basics::head("ab😀", 4), "ab😀");
    assert_eq!(basics::head("ab😀", 3), "ab");
    assert_eq!(basics::head("ab😀", 2), "ab");
    assert_eq!(basics::head("abc", 10), "abc");
    assert_eq!(basics::head("abc", 0), "");
}

#[test]
fn tail_keeps_the_end_of_a_text_without_splitting_an_emoji() {
    assert_eq!(basics::tail("😀ab", 4), "😀ab");
    assert_eq!(basics::tail("😀ab", 3), "ab");
    assert_eq!(basics::tail("abc", 10), "abc");
    assert_eq!(basics::tail("abc", 0), "");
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
        format_duration(Millis(-120_000), &Format::default()),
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
fn final_question_reads_a_question_written_in_bold() {
    assert_eq!(final_question("**Shall we go on?**  \n"), "Shall we go on?");
}

#[test]
fn final_question_finds_the_question_followed_by_a_list_of_choices() {
    let message = "It is ready.\n\nWhich option do you prefer?\n- A: migrate everything\n- B: migrate in batches";
    assert_eq!(final_question(message), "Which option do you prefer?");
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

#[test]
fn one_line_drops_the_spaces_at_the_start() {
    assert_eq!(one_line(" \n a"), "a");
}

#[test]
fn truncate_measures_in_utf16_units_and_leaves_room_for_the_ellipsis() {
    for (text, most, cut) in [
        ("abcd", 4, "abcd"),
        ("abcde", 4, "abc…"),
        ("😀😀😀", 5, "😀😀…"),
    ] {
        assert_eq!(truncate(text, most), cut);
    }
}

#[test]
fn truncate_cuts_between_words_only_past_six_tenths_of_the_length() {
    for (text, cut) in [
        ("abcdef ghijkl", "abcdef…"),
        ("abcde fghijkl", "abcde fgh…"),
        ("abcdef  ghijkl", "abcdef…"),
        ("abcdefg\u{a0}hijkl", "abcdefg\u{a0}h…"),
        ("😀😀😀 abcdef", "😀😀😀…"),
    ] {
        assert_eq!(truncate(text, 10), cut);
    }
}

#[test]
fn fill_replaces_the_names_it_knows_and_leaves_the_rest_as_written() {
    let vars = [
        ("h2", "x"),
        ("a_b", "y"),
        ("a b", "z"),
        ("", "w"),
        ("m", "5"),
    ];
    for (template, filled) in [
        ("{h2} {a_b} {a b} {}", "x y {a b} {}"),
        ("{m, {m}", "{m, 5"),
        ("{ {m} {n}", "{ 5 {n}"),
        ("{{m}}", "{5}"),
    ] {
        assert_eq!(fill(template, &vars), filled);
    }
}

#[test]
fn fill_takes_the_last_value_of_a_name_given_twice() {
    assert_eq!(fill("{name}", &[("name", "a"), ("name", "b")]), "b");
}

#[test]
fn last_sentence_removes_the_marker_of_a_heading_a_quote_or_a_list() {
    for (line, shown) in [
        ("# Title", "Title"),
        ("## Title", "Title"),
        ("> Quoted", "Quoted"),
        ("># Title", "Title"),
        ("* item", "item"),
        ("+ item", "item"),
        ("1. item", "item"),
        ("12) item", "item"),
        ("   - item", "item"),
        ("\u{a0}- item", "item"),
        ("-\u{a0}item", "item"),
        ("#tag", "#tag"),
        ("-item", "-item"),
        ("3 item", "3 item"),
        ("1x item", "1x item"),
        (") item", ") item"),
        ("a item", "a item"),
    ] {
        assert_eq!(last_sentence(line), shown);
    }
}

#[test]
fn last_sentence_removes_up_to_three_marks_of_emphasis() {
    for (line, shown) in [
        ("_word_", "word"),
        ("***word***", "word"),
        ("*_b_*", "b"),
        ("****word****", "****word****"),
        ("word****", "word****"),
        ("x*word*", "x*word"),
        ("*a*b", "a*b"),
    ] {
        assert_eq!(last_sentence(line), shown);
    }
}

#[test]
fn emphasis_opens_after_a_space_or_an_opening_sign_and_onto_a_word() {
    for (line, shown) in [
        ("a\u{a0}*b", "a\u{a0}b"),
        ("(*a", "(a"),
        ("«*a", "«a"),
        ("\"*a", "\"a"),
        ("'*a", "'a"),
        ("-*a", "-*a"),
        ("*1", "1"),
        ("*é", "é"),
        ("*«a", "«a"),
        ("*\"a", "\"a"),
        ("*'a", "'a"),
        ("*(a", "(a"),
        ("*`a`", "a"),
        ("*-a", "*-a"),
    ] {
        assert_eq!(last_sentence(line), shown);
    }
}

#[test]
fn emphasis_closes_after_a_word_or_its_sign_and_before_a_space_or_a_sign() {
    for (line, shown) in [
        ("a1*", "a1"),
        ("é*", "é"),
        ("a?*", "a?"),
        ("a!*", "a!"),
        ("a.*", "a."),
        ("a:*", "a:"),
        ("(a)*", "(a)"),
        ("«a»*", "«a»"),
        ("\"a\"*", "\"a\""),
        ("'a'*", "'a'"),
        ("`a`*", "a"),
        ("a-*", "a-*"),
        ("a*\u{a0}b", "a\u{a0}b"),
        ("a*)", "a)"),
        ("a*.", "a."),
        ("a*,", "a,"),
        ("a*;", "a;"),
        ("a*:", "a:"),
        ("a*!", "a!"),
        ("a*?", "a?"),
        ("a*»", "a»"),
        ("a*\"", "a\""),
        ("a*'", "a'"),
    ] {
        assert_eq!(last_sentence(line), shown);
    }
}

#[test]
fn last_sentence_removes_a_backtick_that_surrounds_nothing() {
    assert_eq!(last_sentence("a ` b"), "a  b");
    assert_eq!(last_sentence("a `` b `c`"), "a  b c");
}

#[test]
fn last_sentence_keeps_what_double_backticks_surround_as_it_is() {
    assert_eq!(last_sentence("Read ``_a_ b`` now"), "Read _a_ b now");
}

#[test]
fn last_sentence_puts_every_code_span_back_in_its_place() {
    let line = "`a` `b` `c` `d` `e` `f` `g` `h` `i` `j` `k`";
    assert_eq!(last_sentence(line), "a b c d e f g h i j k");
}

#[test]
fn a_raw_span_mark_in_a_message_is_read_as_a_letter() {
    for (line, shown) in [
        ("a \u{1}5\u{1} b", "a undefined b"),
        ("a \u{1}\u{1} b", "a \u{1}\u{1} b"),
        ("`x` \u{1}0 b", "x \u{1}0 b"),
    ] {
        assert_eq!(last_sentence(line), shown);
    }
}

#[test]
fn a_sentence_ends_with_a_point_a_mark_or_an_ellipsis() {
    for (line, last) in [
        ("One! Two", "Two"),
        ("One? Two", "Two"),
        ("One… Two", "Two"),
        ("One.\u{a0}Two", "Two"),
        ("One. \u{a0}Two", "Two"),
        ("One; Two", "One; Two"),
    ] {
        assert_eq!(last_sentence(line), last);
    }
}

#[test]
fn marks_after_a_space_stay_with_the_sentence_before_them() {
    for (line, last) in [
        ("Done. Is it? ?", "Is it? ?"),
        ("Done. Is it? !", "Is it? !"),
        ("Done. Is it? -", "-"),
    ] {
        assert_eq!(last_sentence(line), last);
    }
}

#[test]
fn final_question_skips_what_only_completes_the_question() {
    for extra in [
        "  ```\ncode\n  ```",
        "~~~\ncode\n~~~",
        "\u{a0}```\ncode\n\u{a0}```",
        "[yes/no]",
        "1. yes\n12) no",
        "  * yes",
    ] {
        let message = format!("Shall we?\n{extra}");
        assert_eq!(final_question(&message), "Shall we?", "{extra}");
    }
}

#[test]
fn final_question_is_silent_when_something_else_follows_the_question() {
    for answer in ["# Notes", "``\ncode\n``", "-yes"] {
        let message = format!("Shall we?\n{answer}");
        assert_eq!(final_question(&message), "", "{answer}");
    }
}

#[test]
fn final_question_reads_the_last_item_of_a_message_made_of_a_list() {
    assert_eq!(final_question("- One\n- Shall we?"), "Shall we?");
    assert_eq!(final_question("- Shall we?\n- One"), "");
}

#[test]
fn final_question_keeps_a_parenthesis_that_holds_another_one() {
    assert_eq!(final_question("Shall we? (yes (or no))"), "");
}

#[test]
fn final_question_knows_the_full_width_question_mark() {
    assert_eq!(final_question("行きますか？"), "行きますか？");
}

#[test]
fn folder_of_takes_only_a_drive_or_a_share_for_a_windows_path() {
    for (path, folder) in [
        ("c:\\a\\b", "b"),
        ("C:/a\\b", "b"),
        ("1:\\a\\b", "1:\\a\\b"),
        ("ab\\c\\d", "ab\\c\\d"),
        ("C:a\\b", "C:a\\b"),
        ("\\a\\b", "\\a\\b"),
    ] {
        assert_eq!(folder_of(path), folder);
    }
}

#[test]
fn format_duration_changes_unit_at_the_exact_minute() {
    const MINUTE: i64 = 60_000;
    for (duration, said) in [
        (MINUTE - 1, "just now"),
        (MINUTE, "1 min"),
        (60 * MINUTE - 1, "59 min"),
        (60 * MINUTE, "1 h 00"),
        (24 * 60 * MINUTE - 1, "23 h 59"),
        (24 * 60 * MINUTE, "1 d 0 h"),
        (48 * 60 * MINUTE - 1, "1 d 23 h"),
        (48 * 60 * MINUTE, "2 d"),
    ] {
        assert_eq!(format_duration(Millis(duration), &Format::default()), said);
    }
}

#[test]
fn format_clock_counts_back_from_midnight_before_1970() {
    assert_eq!(format_clock(Millis(-1), 0), "23:59");
    assert_eq!(format_clock(Millis(0), -60), "23:00");
}

#[test]
fn a_format_keeps_the_shipped_word_where_the_given_one_is_not_usable() {
    let shipped = Format {
        now: "just now".to_owned(),
        minutes: "{m} min".to_owned(),
        hours: "{h} h {mm}".to_owned(),
        day_hours: "{d} d {h} h".to_owned(),
        days: "{d} d".to_owned(),
        quote: ("“".to_owned(), "”".to_owned()),
        list: ", ".to_owned(),
        detail: ": ".to_owned(),
    };
    for given in [
        json!({"now": 5, "list": null, "detail": []}),
        json!({"quote": ["a", "b", "c"]}),
        json!({"quote": ["a"]}),
        json!({"quote": ["a", 5]}),
        json!(["a"]),
    ] {
        assert_eq!(Format::read(&given), shipped, "{given}");
    }
}

#[test]
fn a_format_takes_the_list_and_the_quotes_it_is_given() {
    let given = json!({"list": " / ", "quote": ["«", "»"]});
    assert_eq!(
        Format::read(&given),
        Format {
            list: " / ".to_owned(),
            quote: ("«".to_owned(), "»".to_owned()),
            ..Format::default()
        }
    );
}

#[test]
fn a_hidden_character_is_written_as_its_code_between_angle_marks() {
    for (text, shown) in [
        ("a\u{1b}b", "a‹U+001B›b"),
        ("\u{61c}", "‹U+061C›"),
        ("\u{10d00}", "‹U+10D00›"),
        ("a\tb", "a  b"),
        ("é ü 😀", "é ü 😀"),
    ] {
        assert_eq!(visible(text), shown);
    }
    assert_eq!(written_out('\n'), "‹U+000A›");
}

#[test]
fn a_text_already_written_out_does_not_change() {
    for (text, shown) in [
        ("a\u{202e}b\u{5d0}c", "a‹U+202E›b‹U+05D0›c"),
        ("⚠\u{fe0f}\u{fe0f}\u{fe0f}", "⚠\u{fe0f}‹U+FE0F›‹U+FE0F›"),
        ("👨\u{200d}\u{fe0f}", "👨‹U+200D›‹U+FE0F›"),
    ] {
        let once = visible(text);
        assert_eq!(once, shown);
        assert_eq!(visible_again(&once), once);
    }
}

#[test]
fn an_emoji_keeps_the_mark_that_belongs_to_it() {
    for (text, shown) in [
        ("⚠\u{fe0f} Forcer", "⚠\u{fe0f} Forcer"),
        ("❤\u{fe0f}", "❤\u{fe0f}"),
        ("⚠\u{fe0f}⚠\u{fe0f}", "⚠\u{fe0f}⚠\u{fe0f}"),
        ("\u{fe0f}⚠", "‹U+FE0F›⚠"),
        ("⚠ \u{fe0f}", "⚠ ‹U+FE0F›"),
        ("a\u{fe0f}", "a‹U+FE0F›"),
        ("1\u{fe0f}", "1‹U+FE0F›"),
        ("#\u{fe0f}", "#‹U+FE0F›"),
        ("*\u{fe0f}", "*‹U+FE0F›"),
        ("1\u{fe0f}\u{20e3} Un", "1‹U+FE0F›‹U+20E3› Un"),
        ("⚠\u{fe0e}", "⚠‹U+FE0E›"),
        ("👨\u{200d}💻", "👨‹U+200D›💻"),
        ("👨\u{200d}", "👨‹U+200D›"),
        ("a\u{200d}b", "a‹U+200D›b"),
    ] {
        assert_eq!(visible(text), shown, "{text:?}");
    }
}

#[test]
fn only_a_symbol_keeps_the_mark_of_an_emoji() {
    let kept = |symbol: char| visible(&format!("{symbol}\u{fe0f}")) == format!("{symbol}\u{fe0f}");
    for (first, last) in [
        ('\u{a9}', '\u{a9}'),
        ('\u{ae}', '\u{ae}'),
        ('\u{203c}', '\u{203c}'),
        ('\u{2049}', '\u{2049}'),
        ('\u{2122}', '\u{2122}'),
        ('\u{2139}', '\u{2139}'),
        ('\u{2190}', '\u{21ff}'),
        ('\u{2300}', '\u{2335}'),
        ('\u{237b}', '\u{23ff}'),
        ('\u{24c2}', '\u{24c2}'),
        ('\u{25a0}', '\u{2775}'),
        ('\u{2794}', '\u{27bf}'),
        ('\u{2900}', '\u{297f}'),
        ('\u{2b00}', '\u{2bff}'),
        ('\u{3030}', '\u{3030}'),
        ('\u{303d}', '\u{303d}'),
        ('\u{3297}', '\u{3297}'),
        ('\u{3299}', '\u{3299}'),
        ('\u{1f000}', '\u{1f0ff}'),
        ('\u{1f170}', '\u{1f171}'),
        ('\u{1f17e}', '\u{1f17f}'),
        ('\u{1f200}', '\u{1f3fa}'),
        ('\u{1f400}', '\u{1faff}'),
    ] {
        let beside = |code: Option<u32>| code.and_then(char::from_u32).unwrap();
        assert!(kept(first) && kept(last), "{first:?} to {last:?}");
        let before = beside(u32::from(first).checked_sub(1));
        let after = beside(u32::from(last).checked_add(1));
        assert!(!kept(before), "before {first:?}");
        assert!(!kept(after), "after {last:?}");
    }
}
