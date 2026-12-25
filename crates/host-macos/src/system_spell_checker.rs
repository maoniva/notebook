use std::ops::Range;
use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};

use block2::RcBlock;
use host_contract::input_offset_from_utf16;
use host_shared::{MisspelledWordsFound, PlatformSpellChecker};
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

struct Asked {
    text: String,
    found: MisspelledWordsFound,
}

impl PlatformSpellChecker for SystemSpellChecker {
    fn find_misspelled_words(&mut self, text: String, found: MisspelledWordsFound) {
        let asked = Asked { text, found };
        let refused = match self
            .asked
            .get_or_insert_with(start_checker_thread)
            .send(asked)
        {
            Ok(()) => return,
            Err(refused) => refused.0,
        };
        (refused.found)(Vec::new());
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
        autoreleasepool(|_| request_check(&checker, document_tag, asked));
    }
}

fn request_check(checker: &NSSpellChecker, document_tag: NSInteger, asked: Asked) {
    let Asked { text, found } = asked;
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
