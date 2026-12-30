pub(super) const OUTPUT_COMMAND: &str = "ΓΡΑΨΕ";

// The parser, runtime and editor share the same word lists.
macro_rules! language_words {
    (keywords: [$($keyword:expr),* $(,)?], builtins: [$($builtin:literal),* $(,)?]) => {
        /// Reserved words, including built-in function names.
        pub const LANGUAGE_KEYWORDS: &[&str] = &[$($keyword,)* $($builtin,)*];
        /// Built-in mathematical functions.
        pub const BUILTINS: &[&str] = &[$($builtin,)*];
    };
}

language_words! {
    keywords: [
        "ΠΡΟΓΡΑΜΜΑ",
        "ΣΤΑΘΕΡΕΣ",
        "ΜΕΤΑΒΛΗΤΕΣ",
        "ΑΡΧΗ",
        "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
        "ΑΚΕΡΑΙΕΣ",
        "ΠΡΑΓΜΑΤΙΚΕΣ",
        "ΧΑΡΑΚΤΗΡΕΣ",
        "ΛΟΓΙΚΕΣ",
        "ΑΚΕΡΑΙΑ",
        "ΠΡΑΓΜΑΤΙΚΗ",
        "ΧΑΡΑΚΤΗΡΑΣ",
        "ΛΟΓΙΚΗ",
        OUTPUT_COMMAND,
        "ΔΙΑΒΑΣΕ",
        "ΑΝ",
        "ΤΟΤΕ",
        "ΑΛΛΙΩΣ_ΑΝ",
        "ΑΛΛΙΩΣ",
        "ΤΕΛΟΣ_ΑΝ",
        "ΕΠΙΛΕΞΕ",
        "ΠΕΡΙΠΤΩΣΗ",
        "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ",
        "ΟΣΟ",
        "ΕΠΑΝΑΛΑΒΕ",
        "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ",
        "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ",
        "ΜΕΧΡΙΣ_ΟΤΟΥ",
        "ΓΙΑ",
        "ΑΠΟ",
        "ΜΕΧΡΙ",
        "ΜΕ_ΒΗΜΑ",
        "ΔΙΑΔΙΚΑΣΙΑ",
        "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ",
        "ΣΥΝΑΡΤΗΣΗ",
        "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ",
        "ΚΑΛΕΣΕ",
        "ΑΛΗΘΗΣ",
        "ΨΕΥΔΗΣ",
        "ΟΧΙ",
        "ΚΑΙ",
        "Ή",
        "DIV",
        "MOD",
    ],
    builtins: [
        "ΗΜ",
        "ΣΥΝ",
        "ΕΦ",
        "Τ_Ρ",
        "ΛΟΓ",
        "Ε",
        "Α_Μ",
        "Α_Τ",
    ]
}
