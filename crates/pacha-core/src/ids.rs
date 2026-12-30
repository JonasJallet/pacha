use crate::basics;
use serde::Serialize;
use std::fmt;

const NICKNAME_MAX: usize = 32;
const SESSION_ID_MIN: usize = 8;
const SESSION_ID_MAX: usize = 64;

macro_rules! text_type {
    ($name:ident) => {
        impl $name {
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}

macro_rules! identifier {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        text_type!($name);

        impl From<&str> for $name {
            fn from(text: &str) -> $name {
                $name(text.to_owned())
            }
        }

        impl From<String> for $name {
            fn from(text: String) -> $name {
                $name(text)
            }
        }

        impl PartialEq<str> for $name {
            fn eq(&self, other: &str) -> bool {
                self.0 == other
            }
        }

        impl PartialEq<&str> for $name {
            fn eq(&self, other: &&str) -> bool {
                self.0 == *other
            }
        }
    };
}

identifier!(SessionId);
identifier!(RequestId);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct Nickname(String);

text_type!(Nickname);

impl SessionId {
    #[must_use]
    pub fn names_a_file(&self) -> bool {
        (SESSION_ID_MIN..=SESSION_ID_MAX).contains(&self.0.len())
            && self
                .0
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
    }
}

impl Nickname {
    #[must_use]
    pub fn read(text: &str) -> Option<Nickname> {
        let clean = basics::trim(text);
        let fits = (1..=NICKNAME_MAX).contains(&clean.chars().count())
            && !clean.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}');
        fits.then(|| Nickname(clean.to_owned()))
    }
}
