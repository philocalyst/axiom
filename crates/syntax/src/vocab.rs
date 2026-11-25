//! The words a book writes from a closed set: the keyword that begins an item, the verb of a dated line, a slot's type.
//!
//! A word is text until it is read. Each closed set is an enum, declared once by [`vocabulary!`] with the word it is
//! written as, and read once by [`Vocabulary::of`]; from then on the code matches the enum, and a word nobody handles
//! is a compile error, not a quiet `_ =>`. The same table answers "did you mean" ([`Vocabulary::nearest`]) and, for the
//! sets an editor offers, completion ([`Offered::detail`]), so no list of words is kept beside the enum it describes.

use crate::nearest;

/// A closed set of words, written as the variants of an enum.
pub trait Vocabulary: Copy + 'static {
    /// Every word, in the order they are offered.
    const ALL: &'static [Self];

    /// The word as a book writes it.
    fn word(self) -> &'static str;

    /// The variant a book's word is, if it is one.
    fn of(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|v| v.word() == word)
    }

    /// Every word as a book writes it.
    fn words<'a>() -> impl Iterator<Item = &'a str> {
        Self::ALL.iter().map(|v| v.word())
    }

    /// The variants whose words are nearest `word`, for "did you mean": closest first.
    fn nearest(word: &str) -> Vec<Self> {
        nearest(word, Self::words()).into_iter().filter_map(Self::of).collect()
    }
}

/// A vocabulary an editor offers: what each word says, beside it in the list.
pub trait Offered: Vocabulary {
    fn detail(self) -> &'static str;
}

/// Declares an enum as a [`Vocabulary`]: each variant with the word a book writes it as and, for a vocabulary an editor
/// offers, what it says after `=>` ([`Offered`]). The derives are the usual ones; a vocabulary that needs more writes
/// them above the enum.
///
/// ```
/// axiom_syntax::vocabulary! {
///     /// How often.
///     pub enum Cadence {
///         Monthly = "monthly",
///         Yearly = "yearly",
///     }
/// }
/// use axiom_syntax::Vocabulary;
/// assert_eq!(Cadence::of("yearly"), Some(Cadence::Yearly));
/// ```
#[macro_export]
macro_rules! vocabulary {
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$vmeta:meta])* $variant:ident = $word:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        $vis enum $name {
            $($(#[$vmeta])* $variant),+
        }

        impl $crate::Vocabulary for $name {
            const ALL: &'static [$name] = &[$($name::$variant),+];

            fn word(self) -> &'static str {
                match self {
                    $($name::$variant => $word),+
                }
            }

            // One match of the words, which the compiler turns into comparisons by length and bytes rather than a walk
            // of the table; two variants written alike are an unreachable pattern, warned at the declaration.
            fn of(word: &str) -> Option<$name> {
                match word {
                    $($word => Some($name::$variant),)+
                    _ => None,
                }
            }
        }
    };
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$vmeta:meta])* $variant:ident = $word:literal => $detail:literal),+ $(,)? }) => {
        $crate::vocabulary! {
            $(#[$meta])*
            $vis enum $name {
                $($(#[$vmeta])* $variant = $word),+
            }
        }

        impl $crate::Offered for $name {
            fn detail(self) -> &'static str {
                match self {
                    $($name::$variant => $detail),+
                }
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Code;

    vocabulary! {
        enum Cadence {
            Monthly = "monthly" => "every month",
            Yearly = "yearly" => "every year",
        }
    }

    #[test]
    fn a_word_is_read_into_its_variant_and_back() {
        assert_eq!(Cadence::of("yearly"), Some(Cadence::Yearly));
        assert_eq!(Cadence::of("Yearly"), None, "words are exact");
        assert_eq!(Cadence::Monthly.word(), "monthly");
        assert_eq!(Cadence::Yearly.detail(), "every year");
        assert_eq!(Cadence::words().collect::<Vec<_>>(), ["monthly", "yearly"]);
    }

    #[test]
    fn a_mistaken_word_is_given_the_variants_nearest_it() {
        assert_eq!(Cadence::nearest("montly"), [Cadence::Monthly]);
        assert!(Cadence::nearest("fortnightly").is_empty());
    }

    #[test]
    fn every_code_is_read_back_by_its_word_and_no_two_share_one() {
        for code in Code::ALL {
            assert_eq!(Code::of(code.word()), Some(*code));
        }
        let mut words: Vec<&str> = Code::words().collect();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), Code::ALL.len());
    }
}
