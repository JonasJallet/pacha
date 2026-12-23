use super::reader_cards::card;
use serde_json::json;

fn halves(old: &str, new: &str) -> Vec<String> {
    let input = json!({"file_path": "/a", "old_string": old, "new_string": new});
    let lines = card("Edit", &input).lines.into_iter().skip(1);
    lines.map(|line| line.text).collect()
}

#[test]
fn two_lines_that_read_alike_show_what_differs() {
    for (old, new, shown) in [
        (
            "all:\n\tcc main.c",
            "all:\n  cc main.c",
            vec!["- all:", "- ‹U+0009›cc main.c", "+ all:", "+   cc main.c"],
        ),
        (
            "mirror = \"https://dl.linux.example/pkg\"",
            "mirror = \"https://dl.linu\u{445}.example/pkg\"",
            vec![
                "- mirror = \"https://dl.linux.example/pkg\"",
                "+ mirror = \"https://dl.linu‹U+0445›.example/pkg\"",
            ],
        ),
        (
            "Все счета ",
            "Все счета",
            vec!["- Все счета‹U+0020›", "+ Все счета"],
        ),
        (
            "\tl’outil",
            "  l’outil",
            vec!["- ‹U+0009›l’outil", "+   l’outil"],
        ),
        (
            "\tParis – Lyon\t",
            "\tParis – Lyon",
            vec!["- ‹U+0009›Paris – Lyon‹U+0009›", "+ ‹U+0009›Paris – Lyon"],
        ),
        (
            "docs\t\u{445}",
            "docs  \u{445}",
            vec!["- docs‹U+0009›\u{445}", "+ docs  \u{445}"],
        ),
        (
            "Paris - Lyon",
            "Paris – Lyon",
            vec!["- Paris - Lyon", "+ Paris ‹U+2013› Lyon"],
        ),
        ("l'outil", "l’outil", vec!["- l'outil", "+ l‹U+2019›outil"]),
        (
            "linux и \u{445}\u{43e}ст",
            "linu\u{445} и \u{445}\u{43e}ст",
            vec![
                "- linux и ‹U+0445›‹U+043E›‹U+0441›т",
                "+ linu‹U+0445› и ‹U+0445›‹U+043E›‹U+0441›т",
            ],
        ),
        ("\u{445}\u{43e}", "xo", vec!["- ‹U+0445›‹U+043E›", "+ xo"]),
        ("sinif", "sınıf", vec!["- sinif", "+ s‹U+0131›n‹U+0131›f"]),
        ("a :", "a\u{a0}:", vec!["- a :", "+ a‹U+00A0›:"]),
        ("字\u{3000}字", "字 字", vec!["- 字‹U+3000›字", "+ 字 字"]),
        (
            "a\n\nb",
            "a\n  \nb",
            vec!["- a", "- ", "- b", "+ a", "+ ‹U+0020›‹U+0020›", "+ b"],
        ),
        ("\tl'a", "  l’a", vec!["- ‹U+0009›l'a", "+   l‹U+2019›a"]),
    ] {
        assert_eq!(halves(old, new), shown, "{old:?} into {new:?}");
    }
}

#[test]
fn every_line_of_a_group_is_shown_with_what_differs_in_it() {
    assert_eq!(halves("a\na ", "a"), ["- a", "- a‹U+0020›", "+ a"]);
    assert_eq!(
        halves("\ta", "\ta\n  a"),
        ["- ‹U+0009›a", "+ ‹U+0009›a", "+   a"]
    );
    assert_eq!(
        halves("b\n\ta – a\n  a – a\n  a - a", "c"),
        [
            "- b",
            "- ‹U+0009›a ‹U+2013› a",
            "-   a ‹U+2013› a",
            "-   a - a",
            "+ c"
        ]
    );
}

#[test]
fn a_line_with_no_other_reading_stays_as_it_is() {
    for (old, new, shown) in [
        ("\ta", "\tb", vec!["-   a", "+   b"]),
        ("\ta ", "\ta \n\tb ", vec!["-   a ", "+   a ", "+   b "]),
        ("l’a", "l’a – b", vec!["- l’a", "+ l’a – b"]),
        ("  a", "    a", vec!["-   a", "+     a"]),
        ("a b", "a  b", vec!["- a b", "+ a  b"]),
    ] {
        assert_eq!(halves(old, new), shown, "{old:?} into {new:?}");
    }
}

#[test]
fn each_pair_of_a_multi_edit_is_compared_alone() {
    let request = card(
        "MultiEdit",
        &json!({"file_path": "/a", "edits": [
            {"old_string": "\ta", "new_string": "  a"},
            {"old_string": "\ta", "new_string": "\tb"},
        ]}),
    );
    let shown = request.lines.iter().map(|line| line.text.as_str());
    assert_eq!(
        shown.collect::<Vec<_>>(),
        ["/a", "- ‹U+0009›a", "+   a", "-   a", "+   b"]
    );
}

#[test]
fn a_half_made_longer_by_its_codes_is_cut_and_said() {
    for (tabs, cut) in [(1_499, false), (1_500, true)] {
        let old = "\t".repeat(tabs) + "a";
        let new = "  ".repeat(tabs) + "a";
        let request = card("Edit", &json!({"old_string": old, "new_string": new}));
        assert_eq!(request.truncated, cut, "{tabs} tabs");
        assert_eq!(request.lines[0].text.ends_with(" …"), cut, "{tabs} tabs");
    }
}
