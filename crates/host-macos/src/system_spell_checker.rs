use std::ops::Range;
use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};

use block2::RcBlock;
use host_apple::{bytes_of_platform_range, platform_range};
use host_contract::PlatformReplacement;
use host_shared::{
    CheckerReplacements, MisspelledWordsFound, PlatformSpellChecker, PlatformSpellingSuggester,
    ReplacementsAskedFor, SpellingsSuggested, TypedTextReplaced, TypingSwitches, capital_for_i,
    capitals_for_each_i, typed_text_replacements,
};
use objc2::MainThreadMarker;
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{
    NSSpellChecker, NSSpellCheckerDidChangeAutomaticCapitalizationNotification,
    NSSpellCheckerDidChangeAutomaticSpellingCorrectionNotification,
};
use objc2_foundation::{
    NSArray, NSInteger, NSNotification, NSNotificationCenter, NSOperationQueue, NSOrthography,
    NSRange, NSString, NSTextCheckingResult, NSTextCheckingType,
};

/// Calls `follow` on the main thread each time the system's switch for corrected words or for capitals changes, until
/// the process ends.
///
/// `follow` should hold what it reaches weakly, since the notification centre keeps it to the end.
pub fn watch_typing_switches(_main_thread: MainThreadMarker, follow: impl Fn() + 'static) {
    let block = RcBlock::new(move |_notification: NonNull<NSNotification>| follow());
    // SAFETY: both are constant strings AppKit defines and never frees.
    let changes = unsafe {
        [
            NSSpellCheckerDidChangeAutomaticSpellingCorrectionNotification,
            NSSpellCheckerDidChangeAutomaticCapitalizationNotification,
        ]
    };
    for change in changes {
        // SAFETY: the block is called only on the main queue, whatever thread posts the notification, and the marker
        // shows that `follow` was made on the main thread too. The centre keeps the returned observer, and with it the
        // block, until the process ends, so neither is freed on another thread.
        let _observer = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(change),
                None,
                Some(&NSOperationQueue::mainQueue()),
                &block,
            )
        };
    }
}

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
    Replacements(JustTyped, TypedTextReplaced),
    ToLearn(String),
}

struct JustTyped {
    text: String,
    replaceable: Range<usize>,
    asked_for: ReplacementsAskedFor,
}

impl Asked {
    fn answer_nothing(self) {
        match self {
            Self::MisspelledWords { found, .. } => found(Vec::new()),
            Self::Spellings { suggested, .. } => suggested(Vec::new()),
            Self::Replacements(_, replaced) => replaced(Vec::new()),
            Self::ToLearn(_) => {}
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

impl PlatformSpellingSuggester for SystemSpellChecker {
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
}

impl PlatformSpellChecker for SystemSpellChecker {
    fn replace_typed(
        &mut self,
        text: String,
        replaceable: Range<usize>,
        asked_for: ReplacementsAskedFor,
        replaced: TypedTextReplaced,
    ) {
        let just_typed = JustTyped {
            text,
            replaceable,
            asked_for,
        };
        self.ask(Asked::Replacements(just_typed, replaced));
    }

    fn learn_spelling(&mut self, word: String) {
        self.ask(Asked::ToLearn(word));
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
            Asked::Replacements(just_typed, replaced) => {
                let from_checker = checker_replacements(&checker, document_tag, &just_typed);
                let switches = TypingSwitches {
                    capitals: just_typed.asked_for.capitals,
                    full_stops: NSSpellChecker::isAutomaticPeriodSubstitutionEnabled(),
                };
                let JustTyped {
                    text, replaceable, ..
                } = just_typed;
                replaced(typed_text_replacements(
                    &text,
                    &replaceable,
                    from_checker,
                    switches,
                ));
            }
            Asked::ToLearn(word) => checker.learnWord(&NSString::from_str(&word)),
        });
    }
}

fn suggested_spellings(
    checker: &NSSpellChecker,
    document_tag: NSInteger,
    text: &str,
    word: &Range<usize>,
) -> Vec<String> {
    let range = platform_range(text, word);
    let looked_at = CheckedText::check(checker, document_tag, text, NSTextCheckingType::Spelling.0);
    checker
        .guessesForWordRange_inString_language_inSpellDocumentWithTag(
            range,
            &looked_at.text,
            Some(&looked_at.language_of(checker, range)),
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
    // (docs/open-questions/0024-apples-spell-checkers-off-the-main-thread.md).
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
        .map(|result| bytes_of_platform_range(text, result.range()))
        .collect();
    words.sort_by_key(|word| word.start);
    words
}

fn misspelled_words_and_kinds_switched_on() -> u64 {
    let switched_kinds = [
        (
            NSSpellChecker::isAutomaticTextReplacementEnabled(),
            NSTextCheckingType::Replacement,
        ),
        (
            NSSpellChecker::isAutomaticQuoteSubstitutionEnabled(),
            NSTextCheckingType::Quote,
        ),
        (
            NSSpellChecker::isAutomaticDashSubstitutionEnabled(),
            NSTextCheckingType::Dash,
        ),
        (
            NSSpellChecker::isAutomaticCapitalizationEnabled(),
            NSTextCheckingType::Correction,
        ),
    ];
    switched_kinds
        .into_iter()
        .filter(|(is_on, _)| *is_on)
        .fold(NSTextCheckingType::Spelling.0, |kinds, (_, kind)| {
            kinds | kind.0
        })
}

const UNDETERMINED_LANGUAGE: &str = "und";

struct CheckedText {
    text: Retained<NSString>,
    results: Retained<NSArray<NSTextCheckingResult>>,
    orthography: Option<Retained<NSOrthography>>,
}

impl CheckedText {
    fn check(checker: &NSSpellChecker, document_tag: NSInteger, text: &str, kinds: u64) -> Self {
        let text = NSString::from_str(text);
        let whole = NSRange::new(0, text.length());
        let mut orthography = None;
        // SAFETY: the range is the whole of the string, no options are given, so none is of a wrong type, the
        // orthography is written to a variable that outlives the call, and no word count is asked for.
        let results = unsafe {
            checker.checkString_range_types_options_inSpellDocumentWithTag_orthography_wordCount(
                &text,
                whole,
                kinds,
                None,
                document_tag,
                Some(&mut orthography),
                std::ptr::null_mut(),
            )
        };
        Self {
            text,
            results,
            orthography,
        }
    }

    fn may_be_english(&self) -> bool {
        self.orthography.as_deref().is_none_or(|orthography| {
            let language = orthography.dominantLanguage().to_string();
            language == UNDETERMINED_LANGUAGE || language.starts_with("en")
        })
    }

    fn language_of(&self, checker: &NSSpellChecker, word: NSRange) -> Retained<NSString> {
        checker
            .languageForWordRange_inString_orthography(
                word,
                &self.text,
                self.orthography.as_deref(),
            )
            .unwrap_or_else(|| checker.language())
    }

    fn corrected_word_for(
        &self,
        checker: &NSSpellChecker,
        document_tag: NSInteger,
        word: NSRange,
    ) -> Option<Retained<NSString>> {
        checker.correctionForWordRange_inString_language_inSpellDocumentWithTag(
            word,
            &self.text,
            &self.language_of(checker, word),
            document_tag,
        )
    }
}

fn checker_replacements(
    checker: &NSSpellChecker,
    document_tag: NSInteger,
    just_typed: &JustTyped,
) -> CheckerReplacements {
    let JustTyped {
        text,
        replaceable,
        asked_for,
    } = just_typed;
    let kinds = misspelled_words_and_kinds_switched_on();
    let looked_at = CheckedText::check(checker, document_tag, text, kinds);
    let mut made = CheckerReplacements::default();
    for result in &looked_at.results {
        let range = bytes_of_platform_range(text, result.range());
        if range.start < replaceable.start || replaceable.end < range.end {
            continue;
        }
        let kind = result.resultType();
        let put_in = result.replacementString().map(|put_in| put_in.to_string());
        if let (NSTextCheckingType::Correction, Some(corrected)) = (kind, &put_in)
            && let Some(capital) = capital_for_i(&text[range.clone()], range.start, corrected)
        {
            made.capitals_for_i
                .extend(asked_for.capitals.then_some(capital));
        } else if kind == NSTextCheckingType::Spelling || kind == NSTextCheckingType::Correction {
            let is_new = made.corrected_words.iter().all(|word| word.range != range);
            let corrected = (is_new && asked_for.corrected_words.allows(&text[range.clone()]))
                .then(|| {
                    looked_at.corrected_word_for(
                        checker,
                        document_tag,
                        platform_range(text, &range),
                    )
                })
                .flatten();
            made.corrected_words
                .extend(corrected.map(|corrected| PlatformReplacement {
                    range,
                    text: corrected.to_string(),
                }));
        } else if let Some(text) = put_in {
            let of_its_kind = if kind == NSTextCheckingType::Replacement {
                &mut made.text_replacements
            } else {
                &mut made.punctuation
            };
            of_its_kind.push(PlatformReplacement { range, text });
        }
    }
    let checker_gives_capitals = NSSpellChecker::isAutomaticCapitalizationEnabled();
    if asked_for.capitals && !checker_gives_capitals && looked_at.may_be_english() {
        made.capitals_for_i = capitals_for_each_i(text);
    }
    made
}
