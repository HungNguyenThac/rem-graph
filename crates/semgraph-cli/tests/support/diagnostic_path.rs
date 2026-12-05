use std::path::Path;

// Windows canonicalization adds a verbatim drive prefix to the fixture;
// the CLI reports the process working directory in its ordinary spelling.
pub fn diagnostic_path(path: &Path) -> &str {
    let text = path.to_str().expect("UTF-8 fixture path");
    #[cfg(windows)]
    if let Some(std::path::Component::Prefix(prefix)) = path.components().next()
        && matches!(prefix.kind(), std::path::Prefix::VerbatimDisk(_))
    {
        return text.strip_prefix(r"\\?\").unwrap();
    }
    text
}
