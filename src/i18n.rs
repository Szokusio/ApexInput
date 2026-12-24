use serde::{Deserialize, Serialize};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Pl,
    En,
}

// UI language belongs to the rendering thread. The input thread reports
// structured diagnostics so switching languages also updates existing errors.
thread_local! {
    static LANGUAGE: Cell<Language> = const { Cell::new(Language::Pl) };
}

pub fn set(language: Language) {
    LANGUAGE.set(language);
}

pub fn english() -> bool {
    LANGUAGE.get() == Language::En
}

pub fn tr(pl: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { pl }
}

macro_rules! localized {
    ($pl:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::english() {
            format!($en $(, $arg)*)
        } else {
            format!($pl $(, $arg)*)
        }
    };
}
