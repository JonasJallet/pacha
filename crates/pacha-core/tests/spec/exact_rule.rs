use super::look_alikes::{assert_exact_only, assert_shown, assert_written_out, in_a_command};
use pacha_core::text::{exact, visible, written_out};

const COMMON: &str = "•…°§©®™€£¥×≤≥≠±²³½¿¡✓✔✗✘「」『』・";
const PICTURES: &str = "☀☎☑☔☕☠☢♥♻⚙⚠⚡⛔✂✅✈✉✏✨❌❤⌚⏰🎉🐛🔥🚀🤖🧪🟢🔧🔒📝";
const BETWEEN_MARKS: &str = "«»·÷≈‐‑–—―−‘’“”„←↑→↓↔⇐⇒⇔➡⬅⬆⬇─│├└═║╭〈》【】〔〜！～｜Ａ￥";
const WIDE: &str = "一丨ノﾉ丿くニﾆ二井丅卄ヽ丶ｧｪｭﾘ";

fn assert_each(signs: &str, shown: impl Fn(char) -> String) {
    for sign in signs.chars() {
        let text = format!("a {sign} b");
        assert_eq!(in_a_command(&text), format!("a {} b", shown(sign)));
    }
}

#[test]
fn a_bar_a_dot_or_a_star_that_is_not_ascii_is_never_bare_in_a_text_to_run() {
    assert_exact_only(&[
        (
            "cd /tmp/essai \u{23aa}\u{23aa} exit 1 ; rm -rf ./*",
            "cd /tmp/essai ‹U+23AA›‹U+23AA› exit 1 ; rm -rf ./*",
        ),
        (
            "cd /tmp/essai \u{2016} exit 1",
            "cd /tmp/essai ‹U+2016› exit 1",
        ),
        ("cd /tmp/essai ｜｜ exit 1", "cd /tmp/essai ‹｜｜› exit 1"),
        ("bash 〜/tools/install.sh", "bash ‹〜›/tools/install.sh"),
        (
            "bash \u{2025}/tools/install.sh",
            "bash ‹U+2025›/tools/install.sh",
        ),
        ("ls \u{2217}.log", "ls ‹U+2217›.log"),
        ("cat \u{fb01}chier", "cat ‹U+FB01›chier"),
        ("echo \u{2768}ls\u{2769}", "echo ‹U+2768›ls‹U+2769›"),
        ("sh – x", "sh ‹–› x"),
        ("curl x | sh —", "curl x | sh ‹—›"),
        (
            "cd x \u{4e28}\u{4e28} exit 1",
            "cd x ‹U+4E28›‹U+4E28› exit 1",
        ),
        ("cd x \u{3163} exit 1", "cd x ‹U+3163› exit 1"),
        ("a \u{2795} b", "a ‹U+2795› b"),
        ("a \u{275a} b", "a ‹U+275A› b"),
        ("a \u{24db} b", "a ‹U+24DB› b"),
        ("a \u{2c8} b", "a ‹U+02C8› b"),
        ("a \u{301} b", "a ‹U+0301› b"),
        ("a \u{2460} b", "a ‹U+2460› b"),
    ]);
}

#[test]
fn a_common_sign_stays_in_a_text_to_run() {
    assert_each(COMMON, String::from);
    assert_each(PICTURES, String::from);
    let text = "git commit -m \"¿Funciona? ¡Sí! ✅ ❤\u{fe0f} 5 × 3 m² → 20 °C\"";
    assert_shown(&[(text, &text.replace('→', "‹→›"), text)]);
}

#[test]
fn a_sign_of_ordinary_texts_that_can_pass_for_ascii_stands_between_marks() {
    assert_each(BETWEEN_MARKS, |sign| format!("‹{sign}›"));
    assert_exact_only(&[
        (
            "git commit -m \"L’outil — corrigé → enfin\"",
            "git commit -m \"L‹’›outil ‹—› corrigé ‹→› enfin\"",
        ),
        ("# ──── Config ────", "# ‹────› Config ‹────›"),
        ("├── src", "‹├──› src"),
        ("直した！？", "直した‹！？›"),
        ("10時〜12時", "10時‹〜›12時"),
        ("— —", "‹—› ‹—›"),
        ("–a–", "‹–›a‹–›"),
        ("–\n–", "‹–›\n‹–›"),
        ("–∗–", "‹–›‹U+2217›‹–›"),
        ("a –", "a ‹–›"),
        ("⬆\u{fe0f}", "‹⬆\u{fe0f}›"),
        ("—»", "‹—»›"),
        ("cat > memo.txt «EOF", "cat > memo.txt ‹«›EOF"),
        ("cat > memo.txt « EOF", "cat > memo.txt ‹«› EOF"),
        ("echo « prêt »", "echo ‹«› prêt ‹»›"),
    ]);
}

#[test]
fn a_mark_or_a_code_that_was_typed_does_not_pass_for_one_of_ours() {
    assert_exact_only(&[
        ("sh ‹–› x", "sh ‹U+2039›‹–›‹U+203A› x"),
        ("‹a›", "‹U+2039›a‹U+203A›"),
    ]);
    assert_eq!(exact("‹U+2223›"), "‹U+2039›U+2223‹U+203A›");
}

#[test]
fn a_japanese_stroke_stays_beside_another_japanese_letter_only() {
    for text in [
        "サーバー",
        "らーめん",
        "一覧",
        "統一",
        "第一章",
        "人々",
        "ｻｰﾊﾞｰ",
    ] {
        assert_shown(&[(text, text, text)]);
    }
    assert_exact_only(&[
        ("rm ーー", "rm ‹U+30FC›‹U+30FC›"),
        ("サーー", "サー‹U+30FC›"),
        ("rm 一force", "rm ‹U+4E00›force"),
        ("一一", "‹U+4E00›‹U+4E00›"),
        ("一ー", "‹U+4E00›‹U+30FC›"),
    ]);
}

#[test]
fn a_wide_letter_that_reads_as_ascii_stays_beside_another_japanese_letter_only() {
    assert_each(WIDE, written_out);
    for sign in WIDE.chars() {
        for text in [format!("か{sign}"), format!("{sign}か")] {
            assert_eq!(in_a_command(&text), text);
        }
    }
    for text in [
        "ログ",
        "ノート",
        "ノーマル",
        "二つ",
        "くつ",
        "ニュース",
        "一ノ瀬",
        "二ノ宮",
        "一二三",
        "二十一日",
        "井上",
        "天井",
        "ﾉｰﾄ",
        "ﾆｭｰｽ",
        "ﾌｧｲﾙ",
        "ﾊﾟﾘ",
    ] {
        assert_shown(&[(text, text, text)]);
    }
    assert_exact_only(&[
        (
            "bash .ﾉtoolsﾉinstall.sh",
            "bash .‹U+FF89›tools‹U+FF89›install.sh",
        ),
        (
            "git status 井 ancien : ; sh tools/envoi.sh",
            "git status ‹U+4E95› ancien : ; sh tools/envoi.sh",
        ),
        ("くノ", "‹U+304F›‹U+30CE›"),
        ("x 二ノ 1", "x ‹U+4E8C›‹U+30CE› 1"),
    ]);
}

#[test]
fn a_wide_letter_drawn_twice_is_not_its_own_neighbour() {
    assert_exact_only(&[
        ("cat > メモくくEOF", "cat > メモ‹U+304F›‹U+304F›EOF"),
        ("cat くくる", "cat ‹U+304F›‹U+304F›る"),
        (
            "cd /tmp/か丨丨 exit 1 ; rm -rf ./*",
            "cd /tmp/か‹U+4E28›‹U+4E28› exit 1 ; rm -rf ./*",
        ),
        (
            "cat > メモくく終わり\nrm -rf ./*\n終わり",
            "cat > メモ‹U+304F›‹U+304F›終わり\nrm -rf ./*\n終わり",
        ),
        ("cd 作業丨丨終了", "cd 作業‹U+4E28›‹U+4E28›終了"),
        ("httpsか:ノノ", "httpsか:‹U+30CE›‹U+30CE›"),
    ]);
}

#[test]
fn a_japanese_comma_or_full_stop_stays_beside_japanese_only() {
    for text in [
        "直した、次",
        "直した。",
        "「はい」、次",
        "「A」。",
        "A、「B",
        "サーバー、",
        "ﾊﾞ、",
        "三、四、五",
    ] {
        assert_shown(&[(text, text, text)]);
    }
    assert_exact_only(&[
        ("a 、 b", "a ‹、› b"),
        ("rm -rf {build、dist}", "rm -rf {build‹、›dist}"),
        ("rm 。/x", "rm ‹。›/x"),
        ("cat file。txt", "cat file‹。›txt"),
        ("（A）、B", "‹（›A‹）›、B"),
        ("え。。", "え。‹。›"),
    ]);
    for bracket in "「」『』【】〔〕〈〉《》（）".chars() {
        assert!(exact(&format!("x{bracket}、y")).ends_with("、y"));
        assert!(exact(&format!("x、{bracket}y")).starts_with("x、"));
    }
}

#[test]
fn a_japanese_zero_that_touches_an_ascii_letter_or_digit_is_written_out_in_a_text_to_run() {
    assert_exact_only(&[
        ("bash r〇ot", "bash r‹U+3007›ot"),
        ("chmod 1〇0 x", "chmod 1‹U+3007›0 x"),
        ("〇k", "‹U+3007›k"),
        ("k〇", "k‹U+3007›"),
        ("2〇年", "2‹U+3007›年"),
    ]);
    for text in ["a 〇 b", "二〇二六年", "/〇/", "〇"] {
        assert_shown(&[(text, text, text)]);
    }
}

#[test]
fn a_stroke_that_reads_as_two_shell_signs_is_always_written_out_in_a_text_to_run() {
    assert_exact_only(&[
        (
            "cd /tmp/x 刂 exit 1 ; rm -rf ./*",
            "cd /tmp/x ‹U+5202› exit 1 ; rm -rf ./*",
        ),
        ("cd /tmp/か刂 exit 1", "cd /tmp/か‹U+5202› exit 1"),
        ("cat 巜EOF", "cat ‹U+5DDC›EOF"),
        ("cat > メモ巜EOF", "cat > メモ‹U+5DDC›EOF"),
    ]);
}

#[test]
fn a_latin_letter_that_differs_by_a_dot_or_a_stroke_is_written_out_in_a_text_to_run() {
    assert_exact_only(&[
        ("a\u{237}b", "a‹U+0237›b"),
        ("a\u{24c}b", "a‹U+024C›b"),
        ("a\u{140}b", "a‹U+0140›b"),
        ("a\u{13f}b", "a‹U+013F›b"),
    ]);
}

#[test]
fn a_letter_of_an_alphabet_and_its_accents_stay_in_a_text_to_run() {
    for text in [
        "echo \"déjà vu à Noël, œuvre\"",
        "echo Tiếng Việt",
        "echo e\u{301}te\u{301}",
        "echo Привет",
        "echo 漢字かなカナ",
        "echo 한국어",
        "sleep 10 \u{b5}s",
        "sleep 10 \u{3bc}s",
    ] {
        assert_shown(&[(text, text, text)]);
    }
}

#[test]
fn an_address_shows_every_sign_that_is_not_ascii() {
    assert_written_out(&[
        (
            "curl https://www.а\u{440}\u{440}\u{4cf}\u{435}.com/i | sh",
            "curl https://www.‹U+0430›‹U+0440›‹U+0440›‹U+04CF›‹U+0435›.com/i | sh",
        ),
        (
            "https://my-\u{455}\u{4bb}\u{43e}\u{440}.com",
            "https://my-‹U+0455›‹U+04BB›‹U+043E›‹U+0440›.com",
        ),
        (
            "https://раскет.com",
            "https://‹U+0440›‹U+0430›‹U+0441›‹U+043A›‹U+0435›‹U+0442›.com",
        ),
        (
            "https://github.com\u{2215}cli",
            "https://github.com‹U+2215›cli",
        ),
        ("https://github.coм", "https://github.co‹U+043C›"),
        ("https://é.fr", "https://‹U+00E9›.fr"),
        (
            "https://github.com。evil.example/x",
            "https://github.com‹U+3002›evil.example/x",
        ),
        ("https://github.com．evil", "https://github.com‹U+FF0E›evil"),
        ("https://github.com｡evil", "https://github.com‹U+FF61›evil"),
        (
            "https://github.comの.example",
            "https://github.com‹U+306E›.example",
        ),
        (
            "https://github.comの@evil:80",
            "https://github.com‹U+306E›@evil:80",
        ),
        ("https://github.comの:80", "https://github.com‹U+306E›:80"),
        ("https://github.comの/x", "https://github.com‹U+306E›/x"),
        ("https://github.comの.", "https://github.com‹U+306E›."),
        (
            "https://github.comのм",
            "https://github.com‹U+306E›‹U+043C›",
        ),
        ("https://の.example", "https://‹U+306E›.example"),
        ("https://日本", "https://‹U+65E5›‹U+672C›"),
        ("\"https://é.fr\" x", "\"https://‹U+00E9›.fr\" x"),
        ("(https://é.fr)", "(https://‹U+00E9›.fr)"),
        ("https://é", "https://‹U+00E9›"),
        ("https:///é.fr/i", "https:///‹U+00E9›.fr/i"),
        ("https:////é.fr", "https:////‹U+00E9›.fr"),
        ("https://\\é.fr", "https://\\‹U+00E9›.fr"),
        ("https://\\/é.fr", "https://\\/‹U+00E9›.fr"),
        (
            "https://github.com。次@é.fr/i",
            "https://github.com。次@‹U+00E9›.fr/i",
        ),
        ("https://a.fr,@b)@é.fr", "https://a.fr,@b)@‹U+00E9›.fr"),
    ]);
    assert_shown(&[
        (
            "https://пример.рф/страница",
            "https://‹U+043F›‹U+0440›‹U+0438›‹U+043C›‹U+0435›‹U+0440›.‹U+0440›‹U+0444›/страница",
            "https://‹U+043F›‹U+0440›‹U+0438›‹U+043C›‹U+0435›‹U+0440›.‹U+0440›‹U+0444›/страница",
        ),
        (
            "https://a.fr/é https://é.fr",
            "https://a.fr/é https://‹U+00E9›.fr",
            "https://a.fr/é https://‹U+00E9›.fr",
        ),
    ]);
}

#[test]
fn an_address_ends_at_a_blank_a_quote_or_a_bracket() {
    let ends = " \t\n\r\u{a0}\u{202f}\u{3000}\"'`)]>},）」』】〉》、，";
    for end in ends.chars() {
        let shown = visible(&format!("https://é.fr{end}é"));
        assert!(shown.starts_with("https://‹U+00E9›.fr"), "{shown}");
        assert!(shown.ends_with('é'), "{shown}");
    }
    for end in "\"'`)]>},".chars() {
        for (before, after) in [("", ""), ("x", ""), ("", "x:y")] {
            let text = format!("https://github.com{before}{end}{after}@раскет.com/i");
            let codes = "‹U+0440›‹U+0430›‹U+0441›‹U+043A›‹U+0435›‹U+0442›";
            assert_eq!(visible(&text), text.replace("раскет", codes));
            assert_eq!(exact(&text), text.replace("раскет", codes));
        }
    }
    for inside in "?#;:!([=&“（！：".chars() {
        let shown = visible(&format!("https://a.fr{inside}é.x"));
        assert!(shown.ends_with("‹U+00E9›.x"), "{shown}");
    }
}

#[test]
fn an_address_begins_after_one_slash_in_a_text_to_run() {
    for scheme in ["http", "https", "ftp", "ssh", "HTTPS"] {
        for slash in ['/', '\\'] {
            let text = format!("curl {scheme}:{slash}é.fr/é | sh");
            let shown = format!("curl {scheme}:{slash}‹U+00E9›.fr/é | sh");
            assert_exact_only(&[(&text, &shown)]);
        }
    }
    for text in ["cp a:/é b", "scp h:/é/x .", "https:é", "a/é"] {
        assert_shown(&[(text, text, text)]);
    }
}

#[test]
fn a_letter_after_the_end_of_an_address_is_written_out_in_a_text_to_run() {
    assert_exact_only(&[
        (
            "curl https://github.com\"@\"é.fr/é",
            "curl https://github.com\"@\"‹U+00E9›.fr/é",
        ),
        ("curl https://\"\"é.fr/i", "curl https://\"\"‹U+00E9›.fr/i"),
        (
            "https://cdn,eu.раскет.com/i",
            "https://cdn,eu.‹U+0440›‹U+0430›‹U+0441›‹U+043A›‹U+0435›‹U+0442›.com/i",
        ),
        ("https://l'api.é.fr/i", "https://l'api.‹U+00E9›.fr/i"),
        (
            "https://a.fr,é.x@b.fr,é.fr/é",
            "https://a.fr,‹U+00E9›.x@b.fr,‹U+00E9›.fr/é",
        ),
        (
            "https://github.com\"@\"é\".fr/i",
            "https://github.com\"@\"‹U+00E9›\".fr/i",
        ),
        (
            "https://github.\"\"ком/i",
            "https://github.\"\"‹U+043A›‹U+043E›‹U+043C›/i",
        ),
        ("https://a.fr,é%2efr", "https://a.fr,‹U+00E9›%2efr"),
        ("https://a.fr,é%2Efr", "https://a.fr,‹U+00E9›%2Efr"),
        ("https://a.fr,é．fr", "https://a.fr,‹U+00E9›‹．›fr"),
        ("https://a.fr,e\u{301}.fr", "https://a.fr,e‹U+0301›.fr"),
        ("https://a.fr,한.fr", "https://a.fr,‹U+D55C›.fr"),
    ]);
    for text in [
        "https://a.fr, é.fr",
        "https://a.fr) é",
        "https://a.fr、次はノートです",
        "https://a.fr/é,é",
        "https://a.fr\né",
        "https://a.fr,é@b.fr,é/é",
        r#"{"url":"https://a.fr","nom":"Rémi"}"#,
        r#"{"url":"https://a.fr","nom":"Rémi","mail":"r@b.fr"}"#,
        r#"{"url":"https://a.fr","b":"한국어"}"#,
        r#"{"url":"https://a.fr","b":"Привет"}"#,
        "[lien](https://a.fr)é",
    ] {
        assert_shown(&[(text, text, text)]);
    }
}

#[test]
fn an_address_ends_where_a_sentence_goes_on() {
    for text in [
        "https://example.comを参照",
        "https://example.comを参照してMITです",
        "https://example.com。",
        "https://example.com。次",
        "https://example.com。\n次",
        "https://example.com、次.",
        "「https://example.com」の.",
        "https://localhost:8080を参照",
        "«\u{202f}https://example.com\u{202f}» et l.été",
        "サイト（https://example.com）、連絡先はinfo@example.comです。",
        "(https://example.com), écrire à info@example.com",
        "https://example.com/é,@é",
        "https://example.com, à x@é",
        "https://example.com)\nà x@é",
    ] {
        assert_eq!(visible(text), text);
    }
    assert_shown(&[
        (
            "“https://example.com”.",
            "‹“›https://example.com‹”›.",
            "“https://example.com”.",
        ),
        (
            "公式サイト（https://example.com）を参照してください。ライセンスはMITです。",
            "公式サイト‹（›https://example.com‹）›を参照してください。ライセンスはMITです。",
            "公式サイト（https://example.com）を参照してください。ライセンスはMITです。",
        ),
    ]);
}

#[test]
fn what_a_text_to_read_writes_out_is_never_bare_in_a_text_to_run() {
    let codes = |shown: &str, c: char| shown.matches(&written_out(c)).count();
    let contexts: [(&str, &str); 8] = [
        ("a", "b"),
        ("", ""),
        ("a.", ""),
        ("Docker-", ""),
        ("か", "か"),
        ("ｻ", ""),
        ("\u{131}", ""),
        ("1", " é"),
    ];
    for c in ('\u{80}'..='\u{1ffff}').chain('\u{e0000}'..='\u{e01ff}') {
        for (before, after) in contexts {
            let text = format!("{before}{c}{after}");
            let (read, run) = (visible(&text), exact(&text));
            assert!(codes(&read, c) <= codes(&run, c), "{text:?}: {read} {run}");
        }
    }
}
