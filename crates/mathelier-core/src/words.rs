//! Messages in the language of the user. The English text is the key, with
//! `{0}`, `{1}` for what is filled in. Without a translation it stays English.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::RwLock;

static WORDS: RwLock<Option<HashMap<String, String>>> = RwLock::new(None);

/// Replaces the language of the whole process. Empty means English.
pub fn set_words(words: HashMap<String, String>) {
    let words = (!words.is_empty()).then_some(words);
    *WORDS.write().unwrap_or_else(|e| e.into_inner()) = words;
}

pub fn fill(key: &str, values: &[&dyn Display]) -> String {
    let words = WORDS.read().unwrap_or_else(|e| e.into_inner());
    let text = words.as_ref().and_then(|w| w.get(key)).map_or(key, |t| t.as_str());
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let b = rest.as_bytes();
        let index = b.get(1).filter(|c| c.is_ascii_digit()).map(|c| usize::from(c - b'0'));
        match index.filter(|_| b.get(2) == Some(&b'}')).and_then(|i| values.get(i)) {
            Some(value) => {
                out.push_str(&value.to_string());
                rest = &rest[3..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// `tr!("At most {0} graphs", 12)`; `scripts/translations.py` finds these.
#[macro_export]
macro_rules! tr {
    ($text:expr $(, $value:expr)* $(,)?) => {
        $crate::words::fill($text, &[$(&$value as &dyn std::fmt::Display),*])
    };
}

/// Marks a text that is translated later.
pub const fn word(text: &'static str) -> &'static str {
    text
}

#[cfg(test)]
mod tests {
    #[test]
    fn fills_in() {
        assert_eq!(tr!("a {1} b {0}{0} {2} {x", 1, "two"), "a two b 11 {2} {x");
        assert_eq!(tr!("{0}", "{0}"), "{0}");
        assert_eq!(tr!("no values"), "no values");
    }
}
