//! Vocabulary, as in Hex: names and terms Kaapi should spell your way.
//!
//! Each entry is a term ("Spell as", e.g. `Kaapi`, `ಬೆಂಗಳೂರು`, `Rajinikanth`) and, optionally, the ways it gets
//! misheard ("Misheard as", e.g. `coffee`, `kapi`). Kaapi uses it twice:
//!
//! 1. **While recognising**: the terms bias tinyasr's beam search toward them (its context biasing), so rare
//!    names come out right more often.
//! 2. **After recognising**: any "misheard as" spelling that still appears as a whole word is replaced by the
//!    term.
//!
//! Stored as `vocabulary.json` beside the settings.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Entry {
    /// How it should be written.
    pub term: String,
    /// Spellings that should become `term` (whole words, any letter case).
    pub misheard: Vec<String>,
}

/// The terms to bias recognition toward (non-empty, trimmed, de-duplicated).
pub fn phrases(entries: &[Entry]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in entries {
        let t = e.term.trim();
        if !t.is_empty() && !out.iter().any(|o| o == t) {
            out.push(t.to_string());
        }
    }
    out
}

/// Letters of a word, including the vowel signs and joiners of Indian scripts (which are not "alphanumeric").
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || ('\u{0900}'..='\u{0DFF}').contains(&c) || c == '\u{200C}' || c == '\u{200D}' || c == '_'
}

/// Replace every whole-word "misheard as" spelling with its term. Longer spellings are tried first, so
/// "new york times" wins over "new york".
pub fn apply(text: &str, entries: &[Entry]) -> String {
    let mut rules: Vec<(String, &str)> = Vec::new();
    for e in entries {
        let term = e.term.trim();
        if term.is_empty() {
            continue;
        }
        for m in &e.misheard {
            let m = m.trim();
            if !m.is_empty() && m != term {
                rules.push((m.to_lowercase(), term));
            }
        }
    }
    if rules.is_empty() {
        return text.to_string();
    }
    rules.sort_by_key(|(m, _)| std::cmp::Reverse(m.chars().count()));

    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = text.to_lowercase().chars().collect();
    if lower.len() != chars.len() {
        // a case mapping changed the length (rare letters): fall back to exact-case matching
        return apply_exact(text, &rules);
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    'outer: while i < chars.len() {
        let at_start = i == 0 || !is_word_char(chars[i - 1]);
        if at_start {
            for (m, term) in &rules {
                let mc: Vec<char> = m.chars().collect();
                let end = i + mc.len();
                if end <= lower.len() && lower[i..end] == mc[..] && (end == chars.len() || !is_word_char(chars[end])) {
                    out.push_str(term);
                    i = end;
                    continue 'outer;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn apply_exact(text: &str, rules: &[(String, &str)]) -> String {
    let mut s = text.to_string();
    for (m, term) in rules {
        s = s.replace(m.as_str(), term);
    }
    s
}

/// Tidy what the settings window sends: trim, drop empty terms and empty or duplicate spellings.
pub fn normalize(entries: Vec<Entry>) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for e in entries {
        let term = e.term.trim().to_string();
        if term.is_empty() {
            continue;
        }
        let mut misheard: Vec<String> = Vec::new();
        for m in e.misheard {
            let m = m.trim().to_string();
            if !m.is_empty() && m != term && !misheard.iter().any(|x| x.to_lowercase() == m.to_lowercase()) {
                misheard.push(m);
            }
        }
        out.push(Entry { term, misheard });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(term: &str, mis: &[&str]) -> Entry {
        Entry { term: term.into(), misheard: mis.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn replaces_whole_words_any_case() {
        let v = vec![e("Kaapi", &["coffee", "kapi"])];
        assert_eq!(apply("I love coffee and Kapi.", &v), "I love Kaapi and Kaapi.");
        assert_eq!(apply("coffeehouse", &v), "coffeehouse", "not inside a longer word");
    }

    #[test]
    fn longest_spelling_wins() {
        let v = vec![e("New York", &["new york"]), e("The New York Times", &["new york times"])];
        assert_eq!(apply("read new york times today", &v), "read The New York Times today");
    }

    #[test]
    fn indian_scripts_respect_word_boundaries() {
        let v = vec![e("ಬೆಂಗಳೂರು", &["ಬೆಂಗಳೂರ"])];
        assert_eq!(apply("ನಾನು ಬೆಂಗಳೂರ ಹೋಗುತ್ತೇನೆ", &v), "ನಾನು ಬೆಂಗಳೂರು ಹೋಗುತ್ತೇನೆ");
        // a vowel sign after the match means it's part of a longer word: leave it
        assert_eq!(apply("ಬೆಂಗಳೂರಿಗೆ", &v), "ಬೆಂಗಳೂರಿಗೆ");
    }

    #[test]
    fn phrases_are_the_terms() {
        let v = vec![e(" Kaapi ", &["coffee"]), e("Kaapi", &[]), e("", &["x"])];
        assert_eq!(phrases(&v), vec!["Kaapi".to_string()]);
    }

    #[test]
    fn normalize_cleans_input() {
        let v = normalize(vec![e("  Rajini ", &["rajni", " ", "Rajni", "Rajini"]), e("   ", &["a"])]);
        assert_eq!(v, vec![e("Rajini", &["rajni"])]);
    }

    #[test]
    fn empty_vocabulary_changes_nothing() {
        assert_eq!(apply("hello", &[]), "hello");
    }
}
