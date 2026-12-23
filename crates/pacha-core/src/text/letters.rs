use super::is_kana;

const STROKES: [char; 2] = ['ー', 'ｰ'];
const AS_FAR_AS: usize = 4;
const ZERO: char = '〇';
const TWO_SHELL_SIGNS: [char; 2] = ['刂', '巜'];
const STOPS: [char; 2] = ['、', '。'];

pub(super) fn is_kanji(c: char) -> bool {
    matches!(
        c,
        '\u{3400}'..='\u{4dbf}'
            | '\u{4e00}'..='\u{9fff}'
            | '\u{f900}'..='\u{faff}'
            | '\u{20000}'..='\u{323af}'
    )
}

pub(super) fn is_japanese_letter(c: char) -> bool {
    is_kana(c) || is_kanji(c) || matches!(c, '々' | '〆' | ZERO)
}

pub(super) fn is_japanese(c: char) -> bool {
    is_kana(c)
        || is_kanji(c)
        || matches!(c, '\u{3001}'..='\u{303f}' | '\u{ff01}'..='\u{ff60}' | '\u{ffe0}'..='\u{ffe6}')
}

pub(super) fn is_latin(c: char) -> bool {
    c.is_ascii_alphabetic()
        || (matches!(c, '\u{c0}'..='\u{2af}' | '\u{1e00}'..='\u{1eff}') && c.is_alphabetic())
}

pub(super) fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}')
}

pub(super) fn is_armenian(c: char) -> bool {
    matches!(c, '\u{531}'..='\u{556}' | '\u{561}'..='\u{587}')
}

fn has_a_case(c: char) -> bool {
    c.is_alphabetic() && (c.is_lowercase() || c.is_uppercase())
}

pub(super) fn is_letter(c: char) -> bool {
    let in_an_alphabet = matches!(
        c,
        '\u{aa}'
            | '\u{ba}'
            | '\u{b5}'
            | '\u{c0}'..='\u{2af}'
            | '\u{370}'..='\u{58f}'
            | '\u{10a0}'..='\u{10ff}'
            | '\u{1c80}'..='\u{1cbf}'
            | '\u{1e00}'..='\u{1fff}'
    );
    (in_an_alphabet && has_a_case(c))
        || is_japanese_letter(c)
        || matches!(c, '\u{ac00}'..='\u{d7a3}')
}

fn is_a_voice_mark(c: char) -> bool {
    matches!(c, '\u{ff9e}'..='\u{ff9f}')
}

pub(super) fn stroke_stays(before: Option<char>) -> bool {
    before.is_some_and(|c| (is_kana(c) || is_a_voice_mark(c)) && !STROKES.contains(&c))
}

fn reads_as_ascii(c: char) -> bool {
    STROKES.contains(&c)
        || matches!(
            c,
            '一' | '丨'
                | '丿'
                | '丶'
                | '二'
                | '丅'
                | '卄'
                | 'く'
                | 'ニ'
                | 'ノ'
                | 'ヽ'
                | 'ﾆ'
                | 'ﾉ'
                | 'ﾘ'
                | 'ｧ'
                | 'ｪ'
                | 'ｭ'
        )
}

fn touches_japanese(c: char, near: impl Iterator<Item = char>) -> bool {
    let mut last = c;
    for next in near.take(AS_FAR_AS) {
        if !reads_as_ascii(next) {
            return is_japanese_letter(next) || is_a_voice_mark(next);
        }
        if next == last {
            return false;
        }
        last = next;
    }
    false
}

pub(super) fn wide_letter_stays(c: char, before: &str, after: &str) -> bool {
    let left = before.chars().next_back();
    let right = after.chars().next();
    if TWO_SHELL_SIGNS.contains(&c) {
        false
    } else if STROKES.contains(&c) {
        stroke_stays(left)
    } else if c == ZERO {
        let is_ascii = |c: char| c.is_ascii_alphanumeric();
        !left.is_some_and(is_ascii) && !right.is_some_and(is_ascii)
    } else {
        !reads_as_ascii(c)
            || touches_japanese(c, before.chars().rev())
            || touches_japanese(c, after.chars())
    }
}

pub(super) fn is_a_stop_of_a_sentence(c: char, before: &str, after: &str) -> bool {
    let touching = [before.chars().next_back(), after.chars().next()];
    let is_japanese = |c: char| {
        is_japanese_letter(c)
            || is_a_voice_mark(c)
            || matches!(c, '\u{3008}'..='\u{3011}' | '\u{3014}'..='\u{3015}' | '（' | '）')
    };
    STOPS.contains(&c) && touching.into_iter().flatten().any(is_japanese)
}

pub(super) fn letter_of_the_card(c: char) -> Option<char> {
    Some(match c {
        '\u{417}' => '3',
        '\u{391}' | '\u{410}' => 'A',
        '\u{392}' | '\u{412}' => 'B',
        '\u{421}' => 'C',
        '\u{395}' | '\u{415}' => 'E',
        '\u{397}' | '\u{41d}' => 'H',
        '\u{399}' | '\u{406}' | '\u{4c0}' | '\u{4cf}' => 'I',
        '\u{408}' => 'J',
        '\u{39a}' | '\u{41a}' | '\u{212a}' => 'K',
        '\u{53c}' => 'L',
        '\u{39c}' | '\u{41c}' => 'M',
        '\u{39d}' => 'N',
        '\u{39f}' | '\u{41e}' | '\u{555}' => 'O',
        '\u{3a1}' | '\u{420}' => 'P',
        '\u{51a}' => 'Q',
        '\u{405}' => 'S',
        '\u{3a4}' | '\u{422}' => 'T',
        '\u{54d}' => 'U',
        '\u{51c}' => 'W',
        '\u{3a7}' | '\u{425}' => 'X',
        '\u{4ae}' => 'Y',
        '\u{396}' => 'Z',
        '\u{430}' => 'a',
        '\u{441}' => 'c',
        '\u{435}' => 'e',
        '\u{261}' | '\u{581}' => 'g',
        '\u{4bb}' | '\u{570}' => 'h',
        '\u{456}' => 'i',
        '\u{458}' => 'j',
        '\u{578}' => 'n',
        '\u{3bf}' | '\u{43e}' | '\u{585}' => 'o',
        '\u{440}' => 'p',
        '\u{51b}' | '\u{566}' => 'q',
        '\u{455}' => 's',
        '\u{57d}' => 'u',
        '\u{51d}' => 'w',
        '\u{445}' => 'x',
        '\u{443}' => 'y',
        '\u{4d2}' => 'Ä',
        '\u{4aa}' => 'Ç',
        '\u{400}' => 'È',
        '\u{401}' => 'Ë',
        '\u{407}' => 'Ï',
        '\u{4e6}' => 'Ö',
        '\u{4d3}' => 'ä',
        '\u{4ab}' => 'ç',
        '\u{450}' => 'è',
        '\u{451}' => 'ë',
        '\u{3af}' => 'í',
        '\u{3ca}' | '\u{457}' => 'ï',
        '\u{3cc}' | '\u{1f79}' => 'ó',
        '\u{4e7}' => 'ö',
        '\u{4ef}' | '\u{4f1}' => 'ÿ',
        '\u{4d0}' => 'Ă',
        '\u{4d1}' => 'ă',
        '\u{4d6}' => 'Ĕ',
        '\u{4d7}' => 'ĕ',
        '\u{1fe9}' => 'Ȳ',
        _ => return None,
    })
}

fn letter_close_to(c: char) -> Option<char> {
    Some(match c {
        '\u{4de}' => '3',
        '\u{10dc}' => '6',
        '\u{472}' => 'B',
        '\u{13f}' => 'L',
        '\u{24c}' => 'R',
        '\u{544}' => 'U',
        '\u{3a5}' | '\u{4b0}' | '\u{1fe8}' => 'Y',
        '\u{4d9}' | '\u{4db}' => 'a',
        '\u{184}' | '\u{10ee}' => 'b',
        '\u{53a}' | '\u{56a}' | '\u{10eb}' => 'd',
        '\u{131}' | '\u{3b9}' => 'i',
        '\u{237}' => 'j',
        '\u{140}' | '\u{1f30}' | '\u{1f31}' => 'l',
        '\u{448}' | '\u{561}' | '\u{57f}' => 'm',
        '\u{3c0}' | '\u{43f}' | '\u{1fc3}' => 'n',
        '\u{3c3}' | '\u{10d8}' | '\u{22f}' => 'o',
        '\u{3c1}' => 'p',
        '\u{563}' => 'q',
        '\u{433}' | '\u{491}' => 'r',
        '\u{3c5}' | '\u{45f}' => 'u',
        '\u{3bd}' | '\u{475}' => 'v',
        '\u{3c7}' => 'x',
        '\u{3aa}' => 'Ï',
        '\u{1f77}' => 'í',
        '\u{1f78}' => 'ò',
        '\u{3cb}' => 'ü',
        '\u{45e}' | '\u{4f3}' => 'ÿ',
        '\u{1fb9}' => 'Ā',
        '\u{1fb8}' => 'Ă',
        '\u{1fd9}' => 'Ī',
        '\u{1fd8}' => 'Ĭ',
        '\u{453}' => 'ŕ',
        '\u{3ab}' => 'Ÿ',
        '\u{1f3e}' | '\u{1f3f}' | '\u{1fda}' => 'I',
        '\u{1fd0}' | '\u{1fd3}' | '\u{1fd6}' => 'ï',
        _ => return None,
    })
}

pub(super) fn letter_like(c: char) -> Option<char> {
    letter_of_the_card(c).or_else(|| letter_close_to(c))
}

pub(super) fn letter_of_another_number(c: char) -> Option<char> {
    Some(match c {
        '\u{b5}' => '\u{3bc}',
        '\u{d0}' | '\u{189}' => '\u{110}',
        '\u{2126}' => '\u{3a9}',
        '\u{212b}' => '\u{c5}',
        '\u{30d8}' => '\u{3078}',
        '\u{30d9}' => '\u{3079}',
        '\u{30da}' => '\u{307a}',
        _ => return None,
    })
}
