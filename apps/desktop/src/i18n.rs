//! Tiny, dependency-free localization for the native shell.

use nimbo_desktop_core::state::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

impl Lang {
    pub fn resolve(language: Language) -> Self {
        match language {
            Language::Ru => Lang::Ru,
            Language::En => Lang::En,
            Language::System => {
                let resolved = language.resolved();
                if matches!(resolved, Language::En) {
                    Lang::En
                } else {
                    Lang::Ru
                }
            }
        }
    }

    pub fn tr(self, ru: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Ru => ru,
            Lang::En => en,
        }
    }

    pub fn is_ru(self) -> bool {
        matches!(self, Lang::Ru)
    }

    /// "4 сервера" / "90 servers" — Russian needs the 1 / 2-4 / 5+ forms.
    pub fn count(
        self,
        count: usize,
        ru: [&'static str; 3],
        en_one: &'static str,
        en_many: &'static str,
    ) -> String {
        let word = match self {
            Lang::Ru => ru_plural(count as u64, ru[0], ru[1], ru[2]),
            Lang::En => {
                if count == 1 {
                    en_one
                } else {
                    en_many
                }
            }
        };
        format!("{count} {word}")
    }
}

/// Russian plural form for a whole number (not for fractions).
pub fn ru_plural(
    count: u64,
    one: &'static str,
    few: &'static str,
    many: &'static str,
) -> &'static str {
    let mod100 = count % 100;
    let mod10 = count % 10;
    if (11..=14).contains(&mod100) {
        many
    } else if mod10 == 1 {
        one
    } else if (2..=4).contains(&mod10) {
        few
    } else {
        many
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_languages_map_directly() {
        assert_eq!(Lang::resolve(Language::Ru), Lang::Ru);
        assert_eq!(Lang::resolve(Language::En), Lang::En);
    }

    #[test]
    fn translations_pick_the_requested_side() {
        assert_eq!(Lang::Ru.tr("Да", "Yes"), "Да");
        assert_eq!(Lang::En.tr("Да", "Yes"), "Yes");
    }

    #[test]
    fn russian_plurals_cover_all_buckets() {
        let ru = ["сервер", "сервера", "серверов"];
        let check = |n, expected| assert_eq!(ru_plural(n, ru[0], ru[1], ru[2]), expected);
        check(1, "сервер");
        check(2, "сервера");
        check(4, "сервера");
        check(11, "серверов");
        check(14, "серверов");
        check(21, "сервер");
        check(22, "сервера");
        check(90, "серверов");
        check(0, "серверов");
    }

    #[test]
    fn counts_use_the_plural_form_per_language() {
        assert_eq!(
            Lang::Ru.count(4, ["сервер", "сервера", "серверов"], "server", "servers"),
            "4 сервера"
        );
        assert_eq!(
            Lang::En.count(4, ["сервер", "сервера", "серверов"], "server", "servers"),
            "4 servers"
        );
    }
}
