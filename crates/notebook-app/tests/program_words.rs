use notebook_app::{UnknownOption, program_words};

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|&word| word.to_owned()).collect()
}

#[test]
fn words_and_the_options_a_program_takes_pass_in_order() {
    assert_eq!(
        program_words(
            words(&["small", "--path", "a.sqlite", "-5"]),
            &["--path", "--if-missing"]
        ),
        Ok(words(&["small", "--path", "a.sqlite", "-5"]))
    );
}

#[test]
fn the_first_word_starting_with_two_dashes_that_is_not_an_option_is_refused() {
    let refusal = program_words(words(&["a.sqlite", "--help", "--verbose"]), &["--path"]);

    assert_eq!(refusal, Err(UnknownOption("--help".to_owned())));
    assert_eq!(refusal.unwrap_err().to_string(), "unknown option --help");
}
