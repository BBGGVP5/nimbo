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
}
