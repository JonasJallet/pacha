use serde_json::{Number, Value};

pub const MAX_EXACT: f64 = 9_007_199_254_740_992.0;

#[expect(
    clippy::cast_possible_truncation,
    reason = "the value is a whole number within the bounds of i64 when it is converted"
)]
pub fn whole(value: f64) -> Option<i64> {
    let bounds = -9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0;
    if value.fract() == 0.0 && bounds.contains(&value) {
        Some(value as i64)
    } else {
        None
    }
}

pub fn serialize_number<S: serde::Serializer>(
    value: &f64,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&number(*value), serializer)
}

pub fn serialize_optional_number<S: serde::Serializer>(
    value: &Option<f64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => serialize_number(value, serializer),
        None => serializer.serialize_none(),
    }
}

pub fn round_half_up(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let floor = x.floor();
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 && x.is_sign_negative() {
        -0.0
    } else {
        rounded
    }
}

pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else if b > a {
        b
    } else if a.is_sign_positive() {
        a
    } else {
        b
    }
}

pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else if b < a {
        b
    } else if a.is_sign_negative() {
        a
    } else {
        b
    }
}

pub fn sign(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 {
        x
    } else if x > 0.0 {
        1.0
    } else {
        -1.0
    }
}

pub fn clamp(value: f64, low: f64, high: f64) -> f64 {
    max(low, min(value, high))
}

fn shortest_digits(x: f64) -> String {
    let shortest = format!("{x:e}");
    let (mantissa, _) = shortest.split_once('e').unwrap_or((&shortest, ""));
    let precision = mantissa
        .chars()
        .filter(char::is_ascii_digit)
        .count()
        .saturating_sub(1);
    let closest = format!("{x:.precision$e}");
    if closest
        .parse::<f64>()
        .is_ok_and(|back| back.to_bits() == x.to_bits())
    {
        closest
    } else {
        shortest
    }
}

pub fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return String::from("NaN");
    }
    if x == 0.0 {
        return String::from("0");
    }
    if x.is_infinite() {
        return String::from(if x < 0.0 { "-Infinity" } else { "Infinity" });
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let scientific = shortest_digits(x.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let k = i32::try_from(digits.len()).unwrap_or(i32::MAX);
    let n = exponent + 1;
    let zeros = |count: i32| "0".repeat(usize::try_from(count).unwrap_or(0));
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", zeros(n - k))
    } else if 0 < n && n <= 21 {
        let (whole, fraction) = digits
            .split_at_checked(usize::try_from(n).unwrap_or(0))
            .unwrap_or((&digits, ""));
        format!("{whole}.{fraction}")
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", zeros(-n))
    } else {
        let power = n - 1;
        let power_sign = if power < 0 { '-' } else { '+' };
        let (first, rest) = digits.split_at_checked(1).unwrap_or((&digits, ""));
        let fraction = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        format!("{first}{fraction}e{power_sign}{}", power.unsigned_abs())
    };
    format!("{sign}{body}")
}

pub fn number(x: f64) -> Value {
    if !x.is_finite() {
        return Value::Null;
    }
    if x.abs() <= MAX_EXACT
        && let Some(whole) = whole(x)
    {
        return Value::from(whole);
    }
    Number::from_f64(x).map_or(Value::Null, Value::Number)
}

pub fn exact_f64(n: i64) -> f64 {
    let [h0, h1, h2, h3, l0, l1, l2, l3] = n.to_be_bytes();
    let high = i32::from_be_bytes([h0, h1, h2, h3]);
    let low = u32::from_be_bytes([l0, l1, l2, l3]);
    f64::from(high) * 4_294_967_296.0 + f64::from(low)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn round_half_up_matches_math_round() {
        assert_eq!(round_half_up(2.5), 3.0);
        assert_eq!(round_half_up(-2.5), -2.0);
        assert_eq!(round_half_up(1.5), 2.0);
        assert_eq!(round_half_up(-1.5), -1.0);
        assert_eq!(round_half_up(0.499_999_999_999_999_94), 0.0);
        assert_eq!(
            round_half_up(4_503_599_627_370_495.5),
            4_503_599_627_370_496.0
        );
        assert!(round_half_up(f64::NAN).is_nan());
    }

    #[test]
    fn numbers_are_written_as_briefly_as_they_can_be_read_back() {
        let cases = [
            (5.0, "5"),
            (-0.0, "0"),
            (1e21, "1e+21"),
            (1e20, "100000000000000000000"),
            (0.000_001, "0.000001"),
            (1e-7, "1e-7"),
            (1.5e300, "1.5e+300"),
            (0.1 + 0.2, "0.30000000000000004"),
            (123_456_789_012_345_680_000.0, "123456789012345680000"),
            (-2.5, "-2.5"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"),
        ];
        for (number, text) in cases {
            assert_eq!(number_to_string(number), text, "{number}");
        }
    }

    #[test]
    fn whole_numbers_stay_integers() {
        assert_eq!(number(144.0), json!(144));
        assert_eq!(number(1.5), json!(1.5));
        assert_eq!(number(f64::NAN), Value::Null);
        assert_eq!(whole(-9_223_372_036_854_775_808.0), Some(i64::MIN));
        assert_eq!(whole(-9_223_372_036_854_777_856.0), None);
        assert_eq!(whole(9_223_372_036_854_774_784.0), Some(i64::MAX - 1023));
        assert_eq!(whole(9_223_372_036_854_775_808.0), None);
        for not_whole in [1.5, -0.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(whole(not_whole), None, "{not_whole}");
        }
    }

    #[test]
    fn numbers_at_the_edge_are_rounded_and_written_the_same_way() {
        assert_eq!(number_to_string(123e-20), "1.23e-18");
        assert_eq!(number_to_string(-1.5e-9), "-1.5e-9");
        assert!(round_half_up(-0.2).is_sign_negative());
    }

    #[test]
    fn a_tie_between_shortest_digits_goes_to_the_even_one() {
        assert_eq!(
            number_to_string(1_519_179_086_687_577.0 + 0.25),
            "1519179086687577.2"
        );
        assert_eq!(
            number_to_string(-1_435_067_362_417_653.0 - 0.25),
            "-1435067362417653.2"
        );
    }

    #[test]
    fn numbers_are_serialized_whole_when_they_are_whole() {
        #[derive(serde::Serialize)]
        struct Probe {
            #[serde(serialize_with = "serialize_number")]
            whole: f64,
            #[serde(serialize_with = "serialize_number")]
            half: f64,
            #[serde(serialize_with = "serialize_optional_number")]
            zero: Option<f64>,
            #[serde(serialize_with = "serialize_optional_number")]
            none: Option<f64>,
        }
        let probe = Probe {
            whole: 144.0,
            half: 1.5,
            zero: Some(-0.0),
            none: None,
        };
        assert_eq!(
            serde_json::to_string(&probe).unwrap(),
            r#"{"whole":144,"half":1.5,"zero":0,"none":null}"#
        );
    }

    #[test]
    fn max_and_min_keep_nan_and_signed_zeros() {
        assert!(max(f64::NAN, 1.0).is_nan());
        assert!(max(1.0, f64::NAN).is_nan());
        assert!(min(f64::NAN, 1.0).is_nan());
        assert!(max(0.0, -0.0).is_sign_positive());
        assert!(max(-0.0, 0.0).is_sign_positive());
        assert!(max(-0.0, -0.0).is_sign_negative());
        assert!(min(0.0, -0.0).is_sign_negative());
        assert!(min(-0.0, 0.0).is_sign_negative());
        assert_eq!(max(2.0, f64::INFINITY), f64::INFINITY);
        assert_eq!(min(-3.0, 2.0), -3.0);
        assert_eq!(round_half_up(-1001.5), -1001.0);
        assert!(round_half_up(-0.4).is_sign_negative());
    }

    #[test]
    fn sign_keeps_the_zeros_and_nan() {
        assert_eq!(sign(-3.5), -1.0);
        assert_eq!(sign(1e-300), 1.0);
        assert_eq!(sign(f64::NEG_INFINITY), -1.0);
        assert!(sign(0.0) == 0.0 && sign(0.0).is_sign_positive());
        assert!(sign(-0.0) == 0.0 && sign(-0.0).is_sign_negative());
        assert!(sign(f64::NAN).is_nan());
    }

    #[test]
    fn clamp_lets_the_low_bound_win() {
        assert_eq!(clamp(5.0, 0.0, 10.0), 5.0);
        assert_eq!(clamp(-5.0, 0.0, 10.0), 0.0);
        assert_eq!(clamp(15.0, 10.0, 0.0), 10.0);
        assert!(clamp(f64::NAN, 0.0, 1.0).is_nan());
        assert!(clamp(-0.0, 0.0, 1.0).is_sign_positive());
    }

    #[test]
    fn whole_numbers_stay_whole_up_to_two_to_the_53() {
        assert_eq!(number(-3.0), json!(-3));
        assert_eq!(
            number(9_007_199_254_740_992.0),
            json!(9_007_199_254_740_992_i64)
        );
        assert_eq!(
            number(-9_007_199_254_740_992.0),
            json!(-9_007_199_254_740_992_i64)
        );
        let beyond = number(9_007_199_254_740_994.0);
        assert!(beyond.is_f64());
        assert_eq!(beyond.as_f64(), Some(9_007_199_254_740_994.0));
    }

    #[test]
    fn whole_numbers_become_floats() {
        let cases = [
            (0, 0.0),
            (-1, -1.0),
            (9_007_199_254_740_992, 9_007_199_254_740_992.0),
            (-9_007_199_254_740_992, -9_007_199_254_740_992.0),
            (9_007_199_254_740_993, 9_007_199_254_740_992.0),
            (i64::MAX, 9_223_372_036_854_775_808.0),
            (i64::MIN, -9_223_372_036_854_775_808.0),
        ];
        for (whole, float) in cases {
            assert_eq!(exact_f64(whole), float, "{whole}");
        }
        assert!(exact_f64(0).is_sign_positive());
    }
}
