//! Compiled regexes for patterns resolution builds from names at run time.
//!
//! A pattern such as `\bclient\b\s*=\s*([A-Z][\w.]*)` is built per reference
//! from its receiver or member name, and the same name recurs across a file's
//! references: compiling it each time was 37% of an incremental sync's
//! resolution (anhduong-academy, 22.6k references). A regex is a pure function
//! of its pattern, so reusing one changes no answer. The receiver and member
//! declaration patterns compile no name at all ([`crate::name_pattern`]).

use std::cell::RefCell;
use std::collections::HashMap;

use regex::Regex;

/// Patterns kept per thread before the map is emptied. A compiled pattern
/// with Unicode `\b`/`\w` holds about 0.5 MB: 1024 entries cost 0.5 GB of
/// RSS for no fewer compiles. References resolve file by file, so repeats
/// are near each other: one entry already cut compiles to 1,305 for 22.6k
/// references, 64 to 928.
///
/// ponytail: clear-on-full, not LRU. Switch to an LRU if a profile shows
/// misses dominating.
const CAPACITY: usize = 64;

thread_local! {
    static CACHE: RefCell<HashMap<String, Option<Regex>>> = RefCell::new(HashMap::new());
}

/// `Regex::new(pattern).ok()`, compiled once per thread while the pattern
/// stays cached. A pattern that fails to compile is remembered as `None`.
pub(crate) fn regex(pattern: &str) -> Option<Regex> {
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(found) = cache.get(pattern) {
            return found.clone();
        }
        if cache.len() >= CAPACITY {
            cache.clear();
        }
        let compiled = Regex::new(pattern).ok();
        cache.insert(pattern.to_owned(), compiled.clone());
        compiled
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_regex_matches_a_fresh_compile_and_stays_bounded() {
        let first = regex(r"\bclient\b\s*=\s*new\s+([A-Za-z_$][\w.$]*)").unwrap();
        let again = regex(r"\bclient\b\s*=\s*new\s+([A-Za-z_$][\w.$]*)").unwrap();
        let text = "const client = new HttpClient(x)";
        assert_eq!(
            first.captures(text).unwrap().get(1).unwrap().as_str(),
            "HttpClient"
        );
        assert_eq!(again.as_str(), first.as_str());
        assert!(regex(r"(unclosed").is_none());
        assert!(regex(r"(unclosed").is_none());
        for n in 0..CAPACITY + 10 {
            assert!(
                regex(&format!(r"\bname{n}\b"))
                    .unwrap()
                    .is_match(&format!("name{n}"))
            );
        }
        CACHE.with(|cache| assert!(cache.borrow().len() <= CAPACITY));
    }
}
