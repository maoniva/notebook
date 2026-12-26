use std::ops::Range;
use std::sync::mpsc::{Receiver, Sender, channel};

use host_apple::bytes_of_platform_range;
use host_shared::{MisspelledWordsFound, PlatformMisspelledWordFinder};
use objc2::rc::{Retained, autoreleasepool};
use objc2::{ClassType, msg_send};
use objc2_foundation::{
    NSArray, NSDataDetector, NSLocale, NSMatchingOptions, NSRange, NSString, NSTextCheckingType,
};
use objc2_ui_kit::UITextChecker;

use super::misspelled_in_every_language::{languages_checked, misspelled_in_every_language};

const WORD_OF_NO_LANGUAGE: &str = "xqzvk";

/// The system's checker of spelling, asked in order from one thread of its own, which starts with the first text to
/// check.
///
/// It marks a word that every language the person prefers finds misspelled, and none in a link or a mail address. A
/// language in which it finds no Latin word misspelled, as Hebrew and Arabic, has no say.
#[derive(Debug, Default)]
pub struct SystemTextChecker {
    asked: Option<Sender<Asked>>,
}

struct Asked {
    text: String,
    found: MisspelledWordsFound,
}

impl PlatformMisspelledWordFinder for SystemTextChecker {
    fn find_misspelled_words(&mut self, text: String, found: MisspelledWordsFound) {
        let asking = self.asked.get_or_insert_with(start_checker_thread);
        if let Err(refused) = asking.send(Asked { text, found }) {
            (refused.0.found)(Vec::new());
        }
    }
}

fn start_checker_thread() -> Sender<Asked> {
    let (asked, to_check) = channel();
    std::thread::spawn(move || check_each(&to_check));
    asked
}

fn check_each(to_check: &Receiver<Asked>) {
    let checker = autoreleasepool(|_| LanguagesChecker::new());
    for Asked { text, found } in to_check {
        found(autoreleasepool(|_| checker.misspelled_words(&text)));
    }
}

struct LanguagesChecker {
    checker: Retained<UITextChecker>,
    languages: Vec<Retained<NSString>>,
    link_detector: Option<Retained<NSDataDetector>>,
}

impl LanguagesChecker {
    fn new() -> Self {
        // SAFETY: `new` takes nothing and gives a checker of its own, which only this thread uses. The binding asks for
        // the main thread, which UIKit's header marks the class for. That this thread may use it rests on tries and not
        // on Apple's word (docs/open-questions/0024-apples-spell-checkers-off-the-main-thread.md).
        let checker: Retained<UITextChecker> = unsafe { msg_send![UITextChecker::class(), new] };
        // SAFETY: the class method takes nothing and gives an array of strings, and touches no view.
        let available: Retained<NSArray<NSString>> =
            unsafe { msg_send![UITextChecker::class(), availableLanguages] };
        let languages = languages_checked(
            &strings_of(&NSLocale::preferredLanguages()),
            &strings_of(&available),
        )
        .iter()
        .map(|language| NSString::from_str(language))
        .filter(|language| !misspelled_in(&checker, language, WORD_OF_NO_LANGUAGE).is_empty())
        .collect();
        Self {
            checker,
            languages,
            link_detector: NSDataDetector::dataDetectorWithTypes_error(NSTextCheckingType::Link.0)
                .ok(),
        }
    }

    fn misspelled_words(&self, text: &str) -> Vec<Range<usize>> {
        let found: Vec<Vec<Range<usize>>> = self
            .languages
            .iter()
            .map(|language| misspelled_in(&self.checker, language, text))
            .collect();
        if found.iter().any(Vec::is_empty) {
            return Vec::new();
        }
        self.links(text).map_or_else(Vec::new, |links| {
            misspelled_in_every_language(&found, &links)
        })
    }

    fn links(&self, text: &str) -> Option<Vec<Range<usize>>> {
        let link_detector = self.link_detector.as_ref()?;
        let platform_text = NSString::from_str(text);
        let whole = NSRange::new(0, platform_text.length());
        let links = link_detector
            .matchesInString_options_range(&platform_text, NSMatchingOptions::empty(), whole)
            .iter()
            .map(|link| bytes_of_platform_range(text, link.range()))
            .collect();
        Some(links)
    }
}

fn misspelled_in(checker: &UITextChecker, language: &NSString, text: &str) -> Vec<Range<usize>> {
    let platform_text = NSString::from_str(text);
    let length = platform_text.length();
    let whole = NSRange::new(0, length);
    let mut words = Vec::new();
    let mut from = 0;
    while let Ok(starting_at) = isize::try_from(from) {
        let word = checker.rangeOfMisspelledWordInString_range_startingAt_wrap_language(
            &platform_text,
            whole,
            starting_at,
            false,
            language,
        );
        if word.location >= length || word.length == 0 {
            break;
        }
        words.push(bytes_of_platform_range(text, word));
        from = word.location + word.length;
    }
    words
}

fn strings_of(strings: &NSArray<NSString>) -> Vec<String> {
    strings.iter().map(|string| string.to_string()).collect()
}
