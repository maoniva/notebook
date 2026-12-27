use host_contract::PlatformReplacement;
use host_shared::{
    CheckerReplacements, TypingSwitches, capital_at_sentence_start, capital_for_i,
    capitals_for_each_i, typed_text_replacements,
};

const BOTH: TypingSwitches = TypingSwitches {
    capitals: true,
    full_stops: true,
};

fn in_place_of(text: &str, replaced: &str, put: &str) -> Vec<PlatformReplacement> {
    let start = text
        .find(replaced)
        .expect("the text holds what is replaced");
    vec![PlatformReplacement {
        range: start..start + replaced.len(),
        text: put.to_owned(),
    }]
}

fn after_replacing(text: &str, from: usize, checker: CheckerReplacements) -> String {
    let made = typed_text_replacements(text, &(from..text.len()), checker, BOTH);
    let mut written = text.to_owned();
    for replacement in made.into_iter().rev() {
        written.replace_range(replacement.range, &replacement.text);
    }
    written
}

fn typed(text: &str) -> String {
    let last_run = text.trim_end().rfind(' ').map_or(0, |space| space + 1);
    after_replacing(text, last_run, CheckerReplacements::default())
}

#[test]
fn a_word_that_starts_the_text_or_follows_the_end_of_a_sentence_gets_a_capital() {
    assert_eq!(typed("some "), "Some ");
    assert_eq!(typed("  some "), "  Some ");
    assert_eq!(typed("It rains. so "), "It rains. So ");
    assert_eq!(typed("Really? yes, "), "Really? Yes, ");
    assert_eq!(typed("Stop! now"), "Stop! Now");
    assert_eq!(typed("“It rains.” so "), "“It rains.” So ");
    assert_eq!(typed("(It rains.) so "), "(It rains.) So ");
    assert_eq!(typed("(well-known) "), "(Well-known) ");
    assert_eq!(typed("“don’t” "), "“Don’t” ");
    assert_eq!(typed("élan "), "Élan ");
}

#[test]
fn a_word_within_a_sentence_or_after_an_abbreviation_gets_no_capital() {
    assert_eq!(typed("It rains "), "It rains ");
    assert_eq!(typed("Tea, e.g. green "), "Tea, e.g. green ");
    assert_eq!(typed("By J. smith "), "By J. smith ");
    assert_eq!(typed("So: yes "), "So: yes ");
    assert_eq!(typed("Well… yes "), "Well… yes ");
}

#[test]
fn a_run_that_is_no_plain_word_gets_no_capital() {
    for text in [
        "https://a.com ",
        "joe@a.com ",
        "a.com ",
        "foo_bar ",
        "iPhone ",
        "i.e. ",
        "3rd ",
        "[x] ",
        "(a) ",
        "{a} ",
        "i ",
        "שלום ",
        "- ",
    ] {
        assert_eq!(typed(text), text);
    }
}

#[test]
fn two_spaces_after_a_word_become_a_full_stop_only_when_both_may_be_replaced() {
    assert_eq!(typed("Word  "), "Word. ");
    assert_eq!(typed("In 1999  "), "In 1999. ");
    assert_eq!(typed("(So)  "), "(So). ");
    assert_eq!(typed("“So”  "), "“So”. ");
    assert_eq!(typed("So.  "), "So.  ");
    assert_eq!(typed("So   "), "So   ");
    assert_eq!(typed("  "), "  ");
    assert_eq!(
        after_replacing("Old  ", 4, CheckerReplacements::default()),
        "Old  "
    );
}

#[test]
fn two_spaces_become_a_full_stop_after_a_quote_that_closes_and_not_after_one_that_opens() {
    assert_eq!(typed("«So»  "), "«So». ");
    assert_eq!(typed("say \"so\"  "), "say \"so\". ");
    assert_eq!(typed("„So“  "), "„So“. ");
    assert_eq!(typed("»So«  "), "»So«. ");
    assert_eq!(typed("« So »  "), "« So ». ");
    assert_eq!(typed("“But I—”  "), "“But I—”. ");
    assert_eq!(typed("\"But I—\"  "), "\"But I—\". ");
    for opened in [
        "« So » say “  ",
        "\"So\" say \"  ",
        "say “  ",
        "say ‘  ",
        "say «  ",
        "say \"  ",
        "say (“  ",
        "say “‘  ",
        "“  ",
    ] {
        assert_eq!(typed(opened), opened);
    }
}

#[test]
fn the_capital_joins_a_corrected_word_and_leaves_a_text_replacement() {
    let corrected = |text: &str| CheckerReplacements {
        corrected_words: in_place_of(text, "teh", "the"),
        ..CheckerReplacements::default()
    };
    assert_eq!(after_replacing("teh ", 0, corrected("teh ")), "The ");
    assert_eq!(after_replacing("(teh) ", 0, corrected("(teh) ")), "(The) ");
    assert_eq!(
        after_replacing("teh.com ", 0, corrected("teh.com ")),
        "the.com "
    );
    assert_eq!(
        typed_text_replacements("teh  ", &(0..5), corrected("teh  "), BOTH),
        [
            PlatformReplacement {
                range: 0..3,
                text: "The".to_owned()
            },
            PlatformReplacement {
                range: 3..5,
                text: ". ".to_owned()
            },
        ]
    );

    let text_replacement = CheckerReplacements {
        text_replacements: in_place_of("teh ", "teh", "tehran"),
        ..corrected("teh ")
    };
    assert_eq!(after_replacing("teh ", 0, text_replacement), "tehran ");
}

#[test]
fn a_corrected_word_gets_its_capital_by_how_it_reads_corrected() {
    let corrected = |put: &str| CheckerReplacements {
        corrected_words: in_place_of("alot ", "alot", put),
        ..CheckerReplacements::default()
    };
    assert_eq!(after_replacing("alot ", 0, corrected("a lot")), "A lot ");
    assert_eq!(after_replacing("alot ", 0, corrected("iPhone")), "iPhone ");
}

#[test]
fn a_word_with_a_mark_made_smart_in_it_gets_its_capital_and_its_mark_in_one() {
    let smart = CheckerReplacements {
        punctuation: in_place_of("don't ", "'", "’"),
        ..CheckerReplacements::default()
    };
    assert_eq!(after_replacing("don't ", 0, smart), "Don’t ");
}

#[test]
fn nothing_that_reaches_outside_the_text_just_typed_is_replaced() {
    let corrected = CheckerReplacements {
        corrected_words: in_place_of("recieve ", "recieve", "receive"),
        punctuation: in_place_of("\"recieve ", "\"", "“"),
        ..CheckerReplacements::default()
    };
    assert_eq!(after_replacing("recieve ", 4, corrected), "recieve ");
}

#[test]
fn an_i_of_the_checkers_gets_its_capital_but_as_one_letter_in_brackets() {
    let checker = |text: &str| CheckerReplacements {
        capitals_for_i: in_place_of(text, "i", "I"),
        ..CheckerReplacements::default()
    };
    assert_eq!(after_replacing("So i ", 3, checker("So i ")), "So I ");
    assert_eq!(after_replacing("(i) ", 0, checker("(i) ")), "(i) ");
    assert_eq!(
        after_replacing("(i think ", 0, checker("(i think ")),
        "(I think "
    );
}

#[test]
fn the_checker_s_capital_for_i_is_taken_alone_and_no_other_correction_with_it() {
    let capital = |word, corrected| {
        capital_for_i(word, 3, corrected).map(|capital| (capital.range, capital.text))
    };
    assert_eq!(capital("i", "I"), Some((3..4, "I".to_owned())));
    assert_eq!(capital("i'm", "I’m"), Some((3..4, "I".to_owned())));
    assert_eq!(capital("i’ll", "I'll"), Some((3..4, "I".to_owned())));
    assert_eq!(capital("dont", "Don't"), None);
    assert_eq!(capital("im", "I'm"), None);
    assert_eq!(capital("it", "It"), None);
    assert_eq!(capital("i'm", "I am"), None);
}

#[test]
fn what_the_checker_would_put_in_with_a_line_break_is_left_out() {
    let of_two_lines = CheckerReplacements {
        text_replacements: in_place_of("My adr ", "adr", "1 Road\nTown"),
        ..CheckerReplacements::default()
    };
    assert_eq!(after_replacing("My adr ", 3, of_two_lines), "My adr ");
}

fn with_a_capital_alone(text: &str) -> String {
    let last_run = text.trim_end().rfind(' ').map_or(0, |space| space + 1);
    let mut written = text.to_owned();
    for made in capital_at_sentence_start(text, &(last_run..text.len())) {
        written.replace_range(made.range, &made.text);
    }
    written
}

#[test]
fn a_host_whose_keyboard_replaces_the_rest_gives_the_start_of_a_sentence_alone_a_capital() {
    assert_eq!(with_a_capital_alone("some "), "Some ");
    assert_eq!(with_a_capital_alone("It rains. teh "), "It rains. Teh ");
    assert_eq!(with_a_capital_alone("It rains. i "), "It rains. I ");
    assert_eq!(with_a_capital_alone("“i’m "), "“I’m ");
    assert_eq!(with_a_capital_alone("so i "), "so i ");
    assert_eq!(with_a_capital_alone("It rains  "), "It rains  ");
    assert_eq!(with_a_capital_alone("(i) "), "(i) ");
    assert_eq!(with_a_capital_alone("iPhone "), "iPhone ");
}

#[test]
fn each_i_that_is_a_word_gets_the_capital_of_english_where_no_checker_gives_one() {
    let mut written = "i think (i’m) in, i'll say i.".to_owned();
    for made in capitals_for_each_i(&written) {
        written.replace_range(made.range, &made.text);
    }

    assert_eq!(written, "I think (I’m) in, I'll say I.");
}
