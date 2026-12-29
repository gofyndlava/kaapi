//! Languages Kaapi offers. tinyasr recognizes exactly one language per recording, and ships several
//! languages in one model pack, so switching between languages of the same pack is instant.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Language {
    /// ISO 639-1 code, as tinyasr names it.
    pub code: &'static str,
    pub name: &'static str,
    pub native: &'static str,
    /// Model pack file stem: `<pack>.tzf.gz` in the TinyASR repository.
    pub pack: &'static str,
}

const fn l(code: &'static str, name: &'static str, native: &'static str, pack: &'static str) -> Language {
    Language { code, name, native, pack }
}

/// South-Indian languages first (Kaapi's focus), then the other Indian languages tinyasr supports.
pub const LANGUAGES: &[Language] = &[
    l("kn", "Kannada", "ಕನ್ನಡ", "ta-te-kn-ml"),
    l("te", "Telugu", "తెలుగు", "ta-te-kn-ml"),
    l("ta", "Tamil", "தமிழ்", "ta-te-kn-ml"),
    l("ml", "Malayalam", "മലയാളം", "ta-te-kn-ml"),
    l("hi", "Hindi", "हिन्दी", "hi-mr-ur"),
    l("mr", "Marathi", "मराठी", "hi-mr-ur"),
    l("ur", "Urdu", "اردو", "hi-mr-ur"),
    l("bn", "Bengali", "বাংলা", "bn"),
    l("gu", "Gujarati", "ગુજરાતી", "gu-bn-pa-si-or-as"),
    l("pa", "Punjabi", "ਪੰਜਾਬੀ", "gu-bn-pa-si-or-as"),
    l("or", "Odia", "ଓଡ଼ିଆ", "gu-bn-pa-si-or-as"),
    l("as", "Assamese", "অসমীয়া", "gu-bn-pa-si-or-as"),
    l("en", "English", "English", "en-es-it-pt"),
];

pub fn find(code: &str) -> Option<&'static Language> {
    LANGUAGES.iter().find(|l| l.code.eq_ignore_ascii_case(code))
}

/// The default language for a fresh install.
pub fn default_language() -> &'static Language {
    &LANGUAGES[0]
}

/// Distinct pack names, in the order first needed.
pub fn packs() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for lang in LANGUAGES {
        if !out.contains(&lang.pack) {
            out.push(lang.pack);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_and_hindi_ship_with_the_south_indian_pack() {
        for code in ["kn", "te", "ta", "ml", "hi", "en"] {
            assert!(is_bundled(find(code).unwrap().pack), "{code}");
        }
        assert!(!is_bundled(find("bn").unwrap().pack));
    }

    #[test]
    fn south_indian_first_and_findable() {
        assert_eq!(default_language().code, "kn");
        assert_eq!(find("TE").unwrap().name, "Telugu");
        assert_eq!(find("ta").unwrap().pack, "ta-te-kn-ml");
        assert!(find("xx").is_none());
    }

    #[test]
    fn codes_unique_and_packs_listed_once() {
        let mut codes: Vec<_> = LANGUAGES.iter().map(|l| l.code).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), LANGUAGES.len());
        let p = packs();
        assert_eq!(p.len(), 5);
        assert!(p.contains(&"ta-te-kn-ml"));
    }
}

/// Approximate download size of a pack in MB (for the UI; the real size comes from the download).
/// Packs every installer ships, so these languages work offline from the first launch: Kannada, Telugu, Tamil,
/// Malayalam, Hindi (with Marathi and Urdu) and English. Must match `scripts/fetch-models.sh`.
pub const BUNDLED_PACKS: &[&str] = &["ta-te-kn-ml", "hi-mr-ur", "en-es-it-pt"];

pub fn is_bundled(pack: &str) -> bool {
    BUNDLED_PACKS.contains(&pack)
}

pub fn pack_size_mb(pack: &str) -> u32 {
    match pack {
        "ta-te-kn-ml" => 37,
        "hi-mr-ur" => 30,
        "bn" => 34,
        "gu-bn-pa-si-or-as" => 37,
        "en-es-it-pt" => 31,
        _ => 35,
    }
}
