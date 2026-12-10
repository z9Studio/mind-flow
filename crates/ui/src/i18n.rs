/// Sets the active application locale.
pub fn init_i18n(locale: &str) {
    let normalized = if locale.trim().is_empty() {
        "en"
    } else {
        locale.trim()
    };
    rust_i18n::set_locale(normalized);
}

#[cfg(test)]
mod tests {
    use rust_i18n::t;

    /// Guards against a locale file that loads but resolves nothing (keys shown raw in the UI).
    #[test]
    fn test_locale_file_resolves_keys_instead_of_echoing_them() {
        super::init_i18n("en");
        for key in [
            "app.title",
            "sidebar.map",
            "map.central",
            "map.new_topic",
            "map.hint",
        ] {
            assert_ne!(t!(key), key, "missing translation for {key}");
        }
    }
}
