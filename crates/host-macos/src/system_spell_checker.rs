use std::ops::Range;
use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};

use block2::RcBlock;
use host_contract::{InputOffset, input_offset_from_utf16, utf16_from_input_offset};
use host_shared::{MisspelledWordsFound, PlatformSpellChecker, SpellingsSuggested};
use objc2::rc::autoreleasepool;
use objc2_app_kit::NSSpellChecker;
use objc2_foundation::{
    NSArray, NSInteger, NSOrthography, NSRange, NSString, NSTextCheckingResult, NSTextCheckingType,
};

/// The system's shared checker of spelling, asked in order from one thread of its own, which starts with the first
/// text to check. It uses one document tag for the app's life.
#[derive(Debug, Default)]
pub struct SystemSpellChecker {
    asked: Option<Sender<Asked>>,
}

enum Asked {
    MisspelledWords {
        text: String,
        found: MisspelledWordsFound,
    },
    Spellings {
        text: String,
        word: Range<usize>,
        suggested: SpellingsSuggested,
    },
    ToLearn(String),
    ToIgnore(String),
}

impl Asked {
    fn answer_nothing(self) {
        match self {
            Self::MisspelledWords { found, .. } => found(Vec::new()),
            Self::Spellings { suggested, .. } => suggested(Vec::new()),
            Self::ToLearn(_) | Self::ToIgnore(_) => {}
        }
    }
}

impl SystemSpellChecker {
    fn ask(&mut self, asked: Asked) {
        let asking = self.asked.get_or_insert_with(start_checker_thread);
        if let Err(refused) = asking.send(asked) {
            refused.0.answer_nothing();
        }
    }
}

impl PlatformSpellChecker for SystemSpellChecker {
    fn find_misspelled_words(&mut self, text: String, found: MisspelledWordsFound) {
        self.ask(Asked::MisspelledWords { text, found });
    }

    fn suggest_spellings(
        &mut self,
        text: String,
        word: Range<usize>,
        suggested: SpellingsSuggested,
    ) {
        self.ask(Asked::Spellings {
            text,
            word,
            suggested,
        });
    }

    fn learn_spelling(&mut self, word: String) {
        self.ask(Asked::ToLearn(word));
    }

    fn ignore_spelling(&mut self, word: String) {
        self.ask(Asked::ToIgnore(word));
    }
}

fn start_checker_thread() -> Sender<Asked> {
    let (asked, to_check) = channel();
    std::thread::spawn(move || check_each(&to_check));
    asked
}

fn check_each(to_check: &Receiver<Asked>) {
    let checker = NSSpellChecker::sharedSpellChecker();
    let document_tag = NSSpellChecker::uniqueSpellDocumentTag();
    for asked in to_check {
        autoreleasepool(|_| match asked {
            Asked::MisspelledWords { text, found } => {
                request_check(&checker, document_tag, text, found);
            }
            Asked::Spellings {
                text,
                word,
                suggested,
            } => suggested(suggested_spellings(&checker, document_tag, &text, &word)),
            Asked::ToLearn(word) => checker.learnWord(&NSString::from_str(&word)),
            Asked::ToIgnore(word) => {
                checker.ignoreWord_inSpellDocumentWithTag(&NSString::from_str(&word), document_tag);
            }
        });
    }
}

fn suggested_spellings(
    checker: &NSSpellChecker,
    document_tag: NSInteger,
    text: &str,
    word: &Range<usize>,
) -> Vec<String> {
    let units = |offset| utf16_from_input_offset(text, InputOffset(offset));
    let start = units(word.start);
    let range = NSRange::new(start, units(word.end) - start);
    checker
        .guessesForWordRange_inString_language_inSpellDocumentWithTag(
            range,
            &NSString::from_str(text),
            None,
            document_tag,
        )
        .map_or_else(Vec::new, |guesses| {
            guesses.iter().map(|guess| guess.to_string()).collect()
        })
}

fn request_check(
    checker: &NSSpellChecker,
    document_tag: NSInteger,
    text: String,
    found: MisspelledWordsFound,
) {
    let platform_text = NSString::from_str(&text);
    let whole = NSRange::new(0, platform_text.length());
    let found = Mutex::new(Some(found));
    let completed = RcBlock::new(
        move |_sequence: NSInteger,
              results: NonNull<NSArray<NSTextCheckingResult>>,
              _orthography: NonNull<NSOrthography>,
              _word_count: NSInteger| {
            // SAFETY: AppKit passes an array that lives for as long as the call to the block.
            let words = misspelled_words(&text, unsafe { results.as_ref() });
            let found = found.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(found) = found {
                found(words);
            }
        },
    );
    // SAFETY: the range is the whole of the string, no options are given, so none is of a wrong type, and the block
    // takes the arguments AppKit's documentation names. What the block holds can be sent to the thread AppKit calls it
    // on: a string and a `Send` function behind a lock. The shared checker is called off the main thread, which Apple's
    // documentation neither allows nor forbids; 1,000 answers there matched the main thread's
    // (docs/open-questions/0024-the-macs-spell-checker-off-the-main-thread.md).
    let _ = unsafe {
        checker
            .requestCheckingOfString_range_types_options_inSpellDocumentWithTag_completionHandler(
                &platform_text,
                whole,
                NSTextCheckingType::Spelling.0,
                None,
                document_tag,
                Some(&completed),
            )
    };
}

fn misspelled_words(text: &str, results: &NSArray<NSTextCheckingResult>) -> Vec<Range<usize>> {
    let mut words: Vec<Range<usize>> = results
        .iter()
        .filter(|result| result.resultType() == NSTextCheckingType::Spelling)
        .map(|result| {
            let range = result.range();
            let offset = |units| input_offset_from_utf16(text, units).0;
            offset(range.location)..offset(range.location + range.length)
        })
        .collect();
    words.sort_by_key(|word| word.start);
    words
}
