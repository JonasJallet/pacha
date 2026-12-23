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
        halves("b\n\ta – a\n  a – a", "c\n  a - a"),
        [
            "- b",
            "- ‹U+0009›a ‹U+2013› a",
            "-   a ‹U+2013› a",
            "+ c",
            "+   a - a"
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
        ("\t字", "    字", vec!["-   字", "+     字"]),
        ("a b", "a  b", vec!["- a b", "+ a  b"]),
    ] {
        assert_eq!(halves(old, new), shown, "{old:?} into {new:?}");
    }
}

#[test]
fn a_wide_sign_that_reads_as_ascii_in_the_other_half_is_written_out() {
    for (old, new, shown) in [
        (
            "p = \"~/tools\"",
            "p = \"〜/tools\"",
            "+ p = \"‹U+301C›/tools\"",
        ),
        (
            "p = \"～/tools\"",
            "p = \"〜/tools\"",
            "+ p = \"‹U+301C›/tools\"",
        ),
        ("./tools", ".ノtools", "+ .‹U+30CE›tools"),
        ("./tools", ".ﾉtools", "+ .‹U+FF89›tools"),
        ("./tools", ".丿tools", "+ .‹U+4E3F›tools"),
        ("a < b", "a く b", "+ a ‹U+304F› b"),
        ("a = b", "a ニ b", "+ a ‹U+30CB› b"),
        ("a = b", "a ﾆ b", "+ a ‹U+FF86› b"),
        ("a = b", "a 二 b", "+ a ‹U+4E8C› b"),
        ("{a,b}", "{a、b}", "+ {a‹U+3001›b}"),
        ("a.b", "a。b", "+ a‹U+3002›b"),
        ("# note", "井 note", "+ ‹U+4E95› note"),
        ("a\\b", "aヽb", "+ a‹U+30FD›b"),
        ("a\\b", "a丶b", "+ a‹U+4E36›b"),
        ("a T b", "a 丅 b", "+ a ‹U+4E05› b"),
        ("a H b", "a 卄 b", "+ a ‹U+5344› b"),
        ("a 7 b", "a ｧ b", "+ a ‹U+FF67› b"),
        ("a : b", "a ｪ b", "+ a ‹U+FF6A› b"),
        ("a O b", "a ｭ b", "+ a ‹U+FF6D› b"),
        ("a . b", "a ﾘ b", "+ a ‹U+FF98› b"),
        ("cat <<EOF", "cat «EOF", "+ cat ‹U+00AB›EOF"),
        ("cat a >>b", "cat a »b", "+ cat a ‹U+00BB›b"),
        ("a - b", "a ー b", "+ a ‹U+30FC› b"),
        ("ｶ-ﾄ", "ｶｰﾄ", "+ ｶ‹U+FF70›ﾄ"),
        ("a - b", "a 一 b", "+ a ‹U+4E00› b"),
        ("a | b", "a 丨 b", "+ a ‹U+4E28› b"),
    ] {
        assert_eq!(halves(old, new)[1], shown, "{old:?} into {new:?}");
    }
}

#[test]
fn only_the_signs_that_differ_are_written_out() {
    for (old, new, shown) in [
        (
            "ノートを開く,次に保存する。",
            "ノートを開く、次に保存する。",
            [
                "- ノートを開く,次に保存する。",
                "+ ノートを開く‹U+3001›次に保存する。",
            ],
        ),
        ("ノ/", "/ノ", ["- ‹U+30CE›/", "+ /‹U+30CE›"]),
        ("l’a – b", "l’a - b", ["- l’a ‹U+2013› b", "+ l’a - b"]),
        ("a‥b‖", "a..b‖", ["- a‹U+2025›b‖", "+ a..b‖"]),
        ("a‥b、", "a..b、", ["- a‹U+2025›b、", "+ a..b、"]),
        (
            "« prêt » : a",
            "« prêt » : b",
            ["- « prêt » : a", "+ « prêt » : b"],
        ),
        (
            "« prêt »",
            "«\u{a0}prêt\u{a0}»",
            ["- « prêt »", "+ «‹U+00A0›prêt‹U+00A0›»"],
        ),
        ("天井", "井戸", ["- 天井", "+ 井戸"]),
        (
            "ノートを開く",
            "ノートを読む",
            ["- ノートを開く", "+ ノートを読む"],
        ),
    ] {
        assert_eq!(halves(old, new), shown, "{old:?} into {new:?}");
    }
}

#[test]
fn an_accent_written_apart_is_told_from_a_whole_letter() {
    for (old, new, shown) in [
        ("\u{e9}", "e\u{301}", ["- \u{e9}", "+ e‹U+0301›"]),
        ("e\u{301}", "\u{e9}", ["- e‹U+0301›", "+ \u{e9}"]),
        (
            "\u{304c}",
            "\u{304b}\u{3099}",
            ["- \u{304c}", "+ \u{304b}‹U+3099›"],
        ),
        (
            "\u{30d1}",
            "\u{30cf}\u{309a}",
            ["- \u{30d1}", "+ \u{30cf}‹U+309A›"],
        ),
        (
            "\u{30d9}",
            "\u{30d8}\u{3099}",
            ["- \u{30d9}", "+ \u{30d8}‹U+3099›"],
        ),
        (
            "\u{439}",
            "\u{438}\u{306}",
            ["- \u{439}", "+ \u{438}‹U+0306›"],
        ),
        (
            "\u{3ce}",
            "\u{3c9}\u{301}",
            ["- \u{3ce}", "+ \u{3c9}‹U+0301›"],
        ),
        ("\u{cf}", "I\u{308}", ["- \u{cf}", "+ I‹U+0308›"]),
        (
            "\u{388}\u{3bb}\u{3b1}",
            "\u{395}\u{301}\u{3bb}\u{3b1}",
            ["- \u{388}\u{3bb}\u{3b1}", "+ \u{395}‹U+0301›\u{3bb}\u{3b1}"],
        ),
        (
            "\u{3cd}",
            "\u{3c5}\u{301}",
            ["- \u{3cd}", "+ \u{3c5}‹U+0301›"],
        ),
        ("\u{388}", "\u{c9}", ["- ‹U+0388›", "+ \u{c9}"]),
        ("すぐ", "すく\u{3099}", ["- すぐ", "+ すく‹U+3099›"]),
        (
            "\u{421}\u{451}",
            "\u{421}\u{435}\u{308}",
            ["- \u{421}\u{451}", "+ \u{421}\u{435}‹U+0308›"],
        ),
        (
            "\u{1ec7}",
            "e\u{323}\u{302}",
            ["- \u{1ec7}", "+ e‹U+0323›‹U+0302›"],
        ),
        (
            "\u{1ec7}",
            "\u{ea}\u{323}",
            ["- \u{1ec7}", "+ \u{ea}‹U+0323›"],
        ),
        (
            "e\u{302}\u{323}",
            "e\u{323}\u{302}",
            ["- e‹U+0302›‹U+0323›", "+ e‹U+0323›‹U+0302›"],
        ),
        (
            "l’\u{e9}t\u{e9} – \u{e0}",
            "l’\u{e9}te\u{301} – \u{e0}",
            [
                "- l’\u{e9}t\u{e9} – \u{e0}",
                "+ l’\u{e9}te‹U+0301› – \u{e0}",
            ],
        ),
    ] {
        assert_eq!(halves(old, new), shown, "{old:?} into {new:?}");
    }
}

#[test]
fn an_accent_that_is_seen_or_that_does_not_change_stays() {
    for (old, new) in [
        ("cre\u{301}er", "creer"),
        ("cr\u{e9}er", "cr\u{e8}er"),
        ("cre\u{301}er", "cre\u{300}er"),
        ("cre\u{301}er a", "cre\u{301}er b"),
        ("\u{304b}\u{3099}", "\u{304b}"),
    ] {
        assert_eq!(halves(old, new), [format!("- {old}"), format!("+ {new}")]);
    }
    let path = "/a/pre\u{301}pare.sh";
    let edit = json!({"file_path": path, "old_string": "\u{e9}", "new_string": "e\u{301}"});
    assert_eq!(card("Edit", &edit).lines[0].text, path);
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

#[test]
fn a_bar_an_i_an_l_and_a_one_read_the_same_in_two_lines() {
    for (old, new, shown) in [
        (
            "u = \"https://apple.com/i\"",
            "u = \"https://\u{430}\u{440}\u{440}\u{4cf}\u{435}.com/i\"",
            "+ u = \"https://‹U+0430›‹U+0440›‹U+0440›‹U+04CF›‹U+0435›.com/i\"",
        ),
        (
            "u = 'apple'",
            "u = '\u{430}\u{440}\u{440}\u{4cf}\u{435}'",
            "+ u = '‹U+0430›‹U+0440›‹U+0440›‹U+04CF›‹U+0435›'",
        ),
        ("a I", "a \u{4cf}", "+ a ‹U+04CF›"),
        ("a 1", "a \u{406}", "+ a ‹U+0406›"),
        ("a |", "a \u{399}", "+ a ‹U+0399›"),
        ("a l", "a \u{2502}", "+ a ‹U+2502›"),
        (
            "cd x || exit 1",
            "cd x \u{23aa}\u{23aa} exit 1",
            "+ cd x ‹U+23AA›‹U+23AA› exit 1",
        ),
        (
            "cd x || exit 1",
            "cd x \u{2016} exit 1",
            "+ cd x ‹U+2016› exit 1",
        ),
        (
            "cd x || exit 1",
            "cd x \u{2551} exit 1",
            "+ cd x ‹U+2551› exit 1",
        ),
        ("../x", "\u{2025}/x", "+ ‹U+2025›/x"),
        ("a::b", "a\u{2237}b", "+ a‹U+2237›b"),
        ("a !!", "a \u{203c}", "+ a ‹U+203C›"),
        ("a ??", "a \u{2047}", "+ a ‹U+2047›"),
        ("a << b", "a \u{226a} b", "+ a ‹U+226A› b"),
        ("a >> b", "a \u{226b} b", "+ a ‹U+226B› b"),
        ("file", "\u{fb01}le", "+ ‹U+FB01›le"),
        ("flag", "\u{fb02}ag", "+ ‹U+FB02›ag"),
        ("a (b)", "a \u{2768}b\u{2769}", "+ a ‹U+2768›b‹U+2769›"),
        ("ls *.log", "ls \u{2217}.log", "+ ls ‹U+2217›.log"),
        ("a && b", "a ＆＆ b", "+ a ‹U+FF06›‹U+FF06› b"),
    ] {
        assert_eq!(halves(old, new), [format!("- {old}"), shown.to_owned()]);
    }
}

#[test]
fn two_letters_outside_ascii_that_read_the_same_are_told_apart() {
    for (old, new, shown) in [
        ("\u{3a9}", "\u{2126}", ["- \u{3a9}", "+ ‹U+2126›"]),
        ("\u{110}", "\u{d0}", ["- \u{110}", "+ ‹U+00D0›"]),
        ("\u{3078}", "\u{30d8}", ["- \u{3078}", "+ ‹U+30D8›"]),
        ("\u{3bc}s", "\u{b5}s", ["- \u{3bc}s", "+ ‹U+00B5›s"]),
        ("→", "→\u{fe0f}", ["- →", "+ →‹U+FE0F›"]),
        ("字  字", "字\u{3000}字", ["- 字  字", "+ 字‹U+3000›字"]),
        ("  字", "\u{3000}字", ["-   字", "+ ‹U+3000›字"]),
    ] {
        assert_eq!(halves(old, new), shown);
    }
}

#[test]
fn a_line_that_does_not_change_or_has_no_other_half_shows_no_code() {
    for (old, new, shown) in [
        (
            "\t}\n  }\na",
            "\t}\n  }\nb",
            vec!["-   }", "-   }", "- a", "+   }", "+   }", "+ b"],
        ),
        ("\n    \na", "b", vec!["- ", "-     ", "- a", "+ b"]),
        ("\ta\n  a", "", vec!["new_string: \"\"", "-   a", "-   a"]),
        (
            "\ta\n  a",
            "  a\n\ta\n\ta",
            vec!["-   a", "-   a", "+   a", "+   a", "+   a"],
        ),
    ] {
        assert_eq!(halves(old, new), shown, "{old:?} into {new:?}");
    }
}

#[test]
fn two_lines_of_ascii_show_no_code_for_a_bar_or_a_letter() {
    for (old, new) in [
        ("a = l", "a = 1"),
        ("Все l", "Все 1"),
        ("a || b", "a ll b"),
        ("字 字", "字  字"),
    ] {
        assert_eq!(halves(old, new), [format!("- {old}"), format!("+ {new}")]);
    }
}
