//! Character classification for word-wise motion.
//!
//! GPUI-free on purpose: this whole `core` module is plain `&str` math so it can
//! be unit-tested without a window, and so both the read-only
//! [`SelectableText`](crate::SelectableText) element and a host's editable text
//! field can share exactly one implementation of "where does a word end".

/// The three classes word-wise motion distinguishes, mirroring Zed's
/// `CharKind` (`editor::movement`).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
pub enum CharKind {
    /// Unicode whitespace.
    Whitespace,
    /// Anything that is neither a word char nor whitespace.
    Punctuation,
    /// Alphanumeric, `_`, or a caller-supplied extra word char.
    Word,
}

/// How to decide whether a char belongs to a word.
///
/// The default mirrors Zed's `CharClassifier::kind` for a plain buffer with no
/// language scope: alphanumeric or `_` is a word char, Unicode whitespace is
/// whitespace, everything else is punctuation.
///
/// `extra_word_chars` widens that set. Two useful presets:
/// [`CharClassifier::PROSE`] (nothing extra — the default) and
/// [`CharClassifier::IDENTIFIER`], which folds `-` and `.` into words so
/// double-clicking `foo-bar.baz` or a kebab-case id selects the whole token.
#[derive(Clone, Debug)]
pub struct CharClassifier {
    extra_word_chars: &'static str,
}

impl Default for CharClassifier {
    fn default() -> Self {
        Self::PROSE
    }
}

impl CharClassifier {
    /// Plain prose: only alphanumerics and `_` are word chars.
    pub const PROSE: Self = Self {
        extra_word_chars: "",
    };

    /// Identifier-ish text (ids, slugs, paths, commands): `-`, `.`, `/`, `:` and
    /// `@` join words, so a double-click grabs the whole token instead of one
    /// fragment. Worth passing for the `id · kind · command` style metadata
    /// lines, where selecting a fragment is never what the user wanted.
    pub const IDENTIFIER: Self = Self {
        extra_word_chars: "-./:@",
    };

    /// A classifier with a custom extra-word-char set.
    pub const fn with_extra_word_chars(extra_word_chars: &'static str) -> Self {
        Self { extra_word_chars }
    }

    /// Classify one char.
    pub fn kind(&self, c: char) -> CharKind {
        if c.is_alphanumeric() || c == '_' || self.extra_word_chars.contains(c) {
            CharKind::Word
        } else if c.is_whitespace() {
            CharKind::Whitespace
        } else {
            CharKind::Punctuation
        }
    }
}

/// Classify a char with the default ([`CharClassifier::PROSE`]) rules.
pub fn char_kind(c: char) -> CharKind {
    CharClassifier::PROSE.kind(c)
}
