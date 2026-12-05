use crate::fixture::{ALLOW_HINT, small_workspace};

const NOT_CHECKED: &str = "  not checked: names a macro puts together from pieces, words in comments, string literals and Markdown, and a function giving a TextOffset unless it is named exactly offset or offsets (docs/not-yet.md)\n";
const GLOSSARY: &str = "# Notebook\n\n## Language\n\n\
                        **Search hit**:\n\
                        A note that holds the search text.\n\
                        _Avoid_: Result, match, search result\n\
                        _Not in code_: search result, search match\n\n\
                        **Notebook switcher**:\n\
                        The control that shows the current notebook.\n\
                        _Avoid_: Notebook picker, notebook menu\n\
                        _Not in code_: notebook menu\n";

fn problem(identifier: &str, fragment: &str, term: &str) -> String {
    format!(
        "names {identifier}, which holds the words \"{fragment}\" that GLOSSARY.md keeps out of code; the term \
         is {term}"
    )
}

#[test]
fn an_identifier_holding_a_fragment_in_any_case_form_fails_naming_the_term() {
    let outcome = small_workspace("glossary_names_case_forms")
        .file("GLOSSARY.md", GLOSSARY)
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub struct SearchMatch;\n\
             fn open_notebook_menu() {}\n\
             const SEARCH_MATCH_LIMIT: usize = 3;\n",
        )
        .check(&["glossary-names"]);

    let place = "glossary-names | crates/notebook-view/src/lib.rs | rule 22: crates/notebook-view/src/lib.rs";
    assert_eq!(
        outcome.output,
        format!(
            "{place}:1 {}\n{place}:2 {}\n{place}:3 {}\nglossary-names: 3 failures\n{NOT_CHECKED}{ALLOW_HINT}",
            problem("SearchMatch", "search match", "Search hit"),
            problem("open_notebook_menu", "notebook menu", "Notebook switcher"),
            problem("SEARCH_MATCH_LIMIT", "search match", "Search hit"),
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_plural_of_a_fragment_fails_once_for_each_line() {
    let outcome = small_workspace("glossary_names_plural")
        .file("GLOSSARY.md", GLOSSARY)
        .file(
            "crates/notebook-app/tests/main.rs",
            "fn shown(search_results: &[u32]) -> usize {\n    search_results.len() + search_results.len()\n}\n\
             struct SearchMatches;\n",
        )
        .check(&["glossary-names"]);

    let place = "glossary-names | crates/notebook-app/tests/main.rs | rule 22: crates/notebook-app/tests/main.rs";
    assert_eq!(
        outcome.output,
        format!(
            "{place}:1 {}\n{place}:2 {}\n{place}:4 {}\nglossary-names: 3 failures\n{NOT_CHECKED}{ALLOW_HINT}",
            problem("search_results", "search result", "Search hit"),
            problem("search_results", "search result", "Search hit"),
            problem("SearchMatches", "search match", "Search hit"),
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn parts_of_words_other_orders_comments_and_strings_pass() {
    let outcome = small_workspace("glossary_names_kept")
        .file("GLOSSARY.md", GLOSSARY)
        .file(
            "crates/notebook-view/src/lib.rs",
            "/// Shows a search match, never a SearchMatch.\n\
             pub struct ResearchMatch;\n\
             pub struct SearchMatcher;\n\
             pub fn match_search() -> &'static str {\n    \"search_match notebook menu\"\n}\n\
             pub fn notebook_switcher_menu() {}\n",
        )
        .check(&["glossary-names"]);

    assert_eq!(outcome.output, format!("glossary-names: ok\n{NOT_CHECKED}"));
    assert!(outcome.succeeded);
}

#[test]
fn a_workspace_without_a_glossary_passes() {
    let outcome = small_workspace("glossary_names_no_glossary")
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub struct SearchMatch;\n",
        )
        .check(&["glossary-names"]);

    assert_eq!(outcome.output, format!("glossary-names: ok\n{NOT_CHECKED}"));
    assert!(outcome.succeeded);
}

#[test]
fn a_field_outside_an_entry_or_with_an_empty_fragment_cannot_run() {
    let outside = small_workspace("glossary_names_outside_entry")
        .file("GLOSSARY.md", "# Notebook\n\n_Not in code_: search match\n")
        .check(&["glossary-names"]);
    let empty = small_workspace("glossary_names_empty_fragment")
        .file(
            "GLOSSARY.md",
            "**Search hit**:\nA note.\n_Not in code_: search match, \n",
        )
        .check(&["glossary-names"]);

    assert_eq!(
        outside.output,
        format!(
            "glossary-names: could not run: GLOSSARY.md:3 has a _Not in code_ field outside a term's entry\n{ALLOW_HINT}"
        )
    );
    assert_eq!(
        empty.output,
        format!(
            "glossary-names: could not run: GLOSSARY.md:3 has an empty fragment in its _Not in code_ field\n{ALLOW_HINT}"
        )
    );
    assert!(!outside.succeeded);
    assert!(!empty.succeeded);
}

#[test]
fn a_repository_without_a_glossary_cannot_run() {
    let outcome = small_workspace("glossary_names_gone")
        .tracked_by_git(&["Cargo.toml"])
        .check(&["glossary-names"]);

    assert_eq!(
        outcome.output,
        format!(
            "glossary-names: could not run: GLOSSARY.md cannot be read in a git repository, which holds one: No \
             such file or directory (os error 2)\n{ALLOW_HINT}"
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_field_that_wraps_onto_the_next_lines_is_read_whole() {
    let outcome = small_workspace("glossary_names_wrapped")
        .file(
            "GLOSSARY.md",
            "**Search hit**:\nA note.\n_Avoid_: Result\n_Not in code_: search match,\n  search\nresult\n\n\
             **Notebook**:\nA collection.\n",
        )
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub struct SearchResult;\n",
        )
        .check(&["glossary-names"]);

    let place = "glossary-names | crates/notebook-view/src/lib.rs | rule 22: crates/notebook-view/src/lib.rs:1";
    assert_eq!(
        outcome.output,
        format!(
            "{place} {}\nglossary-names: 1 failure\n{NOT_CHECKED}{ALLOW_HINT}",
            problem("SearchResult", "search result", "Search hit")
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_function_named_offset_that_gives_a_text_offset_fails_and_one_that_gives_a_number_passes() {
    let outcome = small_workspace("glossary_names_bare_offset")
        .file(
            "crates/notebook-model/tests/main.rs",
            "fn offset(text: &str, byte: usize) -> TextOffset {\n    TextOffset::new(text, byte)\n}\n\
             fn offsets(text: &str) -> Vec<TextOffset> {\n    Vec::new()\n}\n\
             fn text_offset(byte: usize) -> TextOffset {\n    TextOffset::new(\"\", byte)\n}\n",
        )
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub struct ScrollView;\n\
             impl ScrollView {\n    pub const fn offset(&self) -> f64 {\n        0.0\n    }\n}\n\
             pub fn offset(at: TextOffset) -> usize {\n    0\n}\n",
        )
        .check(&["glossary-names"]);

    let place = "glossary-names | crates/notebook-model/tests/main.rs | rule 22: crates/notebook-model/tests/main.rs";
    let problem = |name: &str| {
        format!(
            "names the function {name}, which gives a TextOffset; \"offset\" on its own is a word GLOSSARY.md \
             avoids for a text offset, so the name is text_{name}"
        )
    };
    assert_eq!(
        outcome.output,
        format!(
            "{place}:1 {}\n{place}:4 {}\nglossary-names: 2 failures\n{NOT_CHECKED}{ALLOW_HINT}",
            problem("offset"),
            problem("offsets"),
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_return_type_after_an_arrow_or_array_in_a_parameter_and_self_in_an_impl_of_text_offset_are_read() {
    let outcome = small_workspace("glossary_names_signatures")
        .file(
            "crates/notebook-model/src/lib.rs",
            "pub fn offset(at: impl Fn() -> TextOffset) -> f32 {\n    0.0\n}\n\
             pub fn offsets(bytes: [u8; 2]) -> Vec<TextOffset> {\n    Vec::new()\n}\n\
             impl TextOffset {\n    pub const fn offset(self) -> Self {\n        self\n    }\n}\n\
             impl<T> Shown for Vec<T> {\n    fn offset(&self) -> Self {\n        Self::new()\n    }\n}\n",
        )
        .check(&["glossary-names"]);

    let place = "glossary-names | crates/notebook-model/src/lib.rs | rule 22: crates/notebook-model/src/lib.rs";
    let problem = |name: &str| {
        format!(
            "names the function {name}, which gives a TextOffset; \"offset\" on its own is a word GLOSSARY.md \
             avoids for a text offset, so the name is text_{name}"
        )
    };
    assert_eq!(
        outcome.output,
        format!(
            "{place}:4 {}\n{place}:8 {}\nglossary-names: 2 failures\n{NOT_CHECKED}{ALLOW_HINT}",
            problem("offsets"),
            problem("offset"),
        )
    );
    assert!(!outcome.succeeded);
}
