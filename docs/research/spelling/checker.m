// Asks the Mac's shared spell checker the questions of docs/research/spelling.md. It learns no word and sets nothing:
// a switch is tried by naming it on the command line, which reaches this process alone.
// clang -fobjc-arc -framework AppKit checker.m -o checker && ./checker answers|capitals|replacements|times|threads|settings|typing
#import <AppKit/AppKit.h>

static NSSpellChecker *checker;
static NSInteger tag;

static void pump(double seconds) {
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:seconds]];
}

static void show(NSArray<NSTextCheckingResult *> *results, NSString *text) {
    for (NSTextCheckingResult *result in results) {
        if (result.resultType == NSTextCheckingTypeOrthography) {
            printf("    orthography %s\n", result.orthography.dominantLanguage.UTF8String);
            continue;
        }
        printf("    type 0x%llx at %lu+%lu '%s' -> '%s'\n", (unsigned long long)result.resultType,
               result.range.location, result.range.length, [text substringWithRange:result.range].UTF8String,
               result.replacementString.UTF8String ?: "none");
    }
}

static NSArray *check(NSString *text, NSTextCheckingTypes types) {
    return [checker checkString:text range:NSMakeRange(0, text.length) types:types options:nil
         inSpellDocumentWithTag:tag orthography:NULL wordCount:NULL];
}

static void answers(void) {
    for (NSString *text in @[@"I recieve teh letter", @"teh", @"te", @"😀 recieve", @"HTTPX NASAA iPhnoe foo_barr abc123x",
                             @"see https://exampel.com/recieve and joe@exampel.com", @"the the cat", @"dont cant wont",
                             @"Ich habe das Buch gelesen und es war sehr schön", @"Bonjour, je vais à la maison demaim",
                             @"A line\nanothr line", @"naïve café résumé", @"don’t isn’tt", @"well-knwon", @""]) {
        printf("  \"%s\"\n", text.UTF8String);
        show(check(text, NSTextCheckingTypeSpelling | NSTextCheckingTypeOrthography), text);
    }
    for (NSString *word in @[@"recieve", @"teh", @"anothr", @"xqzvkjw", @"wrod"]) {
        NSArray *guesses = [checker guessesForWordRange:NSMakeRange(0, word.length) inString:word language:nil
                                 inSpellDocumentWithTag:tag];
        NSString *correction = [checker correctionForWordRange:NSMakeRange(0, word.length) inString:word
                                                      language:checker.language inSpellDocumentWithTag:tag];
        printf("  guesses for %s: %s; correction %s\n", word.UTF8String,
               [guesses componentsJoinedByString:@", "].UTF8String, correction.UTF8String ?: "none");
    }
    NSInteger other = [NSSpellChecker uniqueSpellDocumentTag];
    [checker ignoreWord:@"recieve" inSpellDocumentWithTag:tag];
    printf("  after ignoring recieve: %lu in its document", check(@"recieve Recieve", NSTextCheckingTypeSpelling).count);
    printf(", %lu in another\n", [checker checkString:@"recieve Recieve" range:NSMakeRange(0, 15)
        types:NSTextCheckingTypeSpelling options:nil inSpellDocumentWithTag:other orthography:NULL wordCount:NULL].count);
    printf("  all typing types:\n");
    for (NSString *text in @[@"he said \"hello\" and it's fine", @"one -- two --- three", @"wait... (c) 1/2", @"teh ", @"i am ",
                             @"end.  next", @"end  ", @"hello. world ", @"omw ", @"- ", @"- item", @"dont ", @"recieve "]) {
        printf("  \"%s\"\n", text.UTF8String);
        show(check(text, NSTextCheckingTypeSpelling | NSTextCheckingTypeCorrection | NSTextCheckingTypeReplacement |
                             NSTextCheckingTypeQuote | NSTextCheckingTypeDash), text);
    }
}

static void capitals(void) {
    for (NSString *text in @[@"hello. world ", @"Hello. world is", @"end  ", @"End  next"]) {
        printf("  every type for \"%s\"\n", text.UTF8String);
        show(check(text, NSTextCheckingAllTypes), text);
    }
    NSString *text = @"Hello. world is";
    printf("  correction of its world: %s\n", [checker correctionForWordRange:NSMakeRange(7, 5) inString:text
        language:checker.language inSpellDocumentWithTag:tag].UTF8String ?: "none");
    for (NSString *alone in @[@"teh", @"foo_barr", @"Ich habe das Buch"]) {
        NSRange found = [checker checkSpellingOfString:alone startingAt:0 language:@"en" wrap:NO
                                inSpellDocumentWithTag:tag wordCount:NULL];
        printf("  \"%s\" as English: first misspelled at %ld\n", alone.UTF8String,
               found.length ? (long)found.location : -1L);
    }
}

// The person's text replacements are theirs: this counts the ones the checker finds and prints none.
static void replacements(void) {
    __block NSUInteger found = 0;
    [checker.userReplacementsDictionary enumerateKeysAndObjectsUsingBlock:^(NSString *key, NSString *with, BOOL *stop) {
        NSString *text = [NSString stringWithFormat:@"so %@ then", key];
        for (NSTextCheckingResult *result in check(text, NSTextCheckingTypeReplacement)) {
            found += result.range.location == 3 && [result.replacementString isEqual:with];
        }
    }];
    printf("  the checker finds %lu of the person's %lu text replacements\n", found, checker.userReplacementsDictionary.count);
}

static NSString *block(int words, int seed) {
    NSArray *some = [@"the quick brown fox writes a longer note about gardens rivers and quiet evenings while recieve anothr letter comes from her sister" componentsSeparatedByString:@" "];
    NSMutableArray *chosen = [NSMutableArray array];
    unsigned state = seed * 7919 + 17;
    for (int i = 0; i < words; i++) {
        state = state * 1103515245 + 12345;
        [chosen addObject:some[(state >> 16) % some.count]];
    }
    return [chosen componentsJoinedByString:@" "];
}

static int compare(const void *a, const void *b) {
    double x = *(double *)a, y = *(double *)b;
    return (x > y) - (x < y);
}

static void times(void) {
    double start = CACurrentMediaTime();
    check(@"first", NSTextCheckingTypeSpelling);
    printf("  first check of the process: %.2f ms\n", (CACurrentMediaTime() - start) * 1000);
    NSString *typed = @"a recieve anothr wrod freind beleive seperate untill tommorow";
    __block double slowest_guess = 0, slowest_correction = 0, guesses = 0, corrections = 0;
    __block int asked = 0;
    [typed enumerateSubstringsInRange:NSMakeRange(2, typed.length - 2) options:NSStringEnumerationByWords
                           usingBlock:^(NSString *word, NSRange range, NSRange around, BOOL *stop) {
        double before = CACurrentMediaTime();
        [checker guessesForWordRange:range inString:typed language:nil inSpellDocumentWithTag:tag];
        double between = CACurrentMediaTime();
        NSString *language = [checker languageForWordRange:range inString:typed orthography:nil];
        [checker correctionForWordRange:range inString:typed language:language ?: checker.language
                 inSpellDocumentWithTag:tag];
        double after = CACurrentMediaTime();
        guesses += between - before;
        corrections += after - between;
        slowest_guess = MAX(slowest_guess, between - before);
        slowest_correction = MAX(slowest_correction, after - between);
        asked++;
    }];
    printf("  %d words: guesses average %.2f, slowest %.2f ms; correction average %.2f, slowest %.2f ms\n", asked,
           guesses / asked * 1000, slowest_guess * 1000, corrections / asked * 1000, slowest_correction * 1000);
    int sizes[] = {10, 100, 1000};
    for (int s = 0; s < 3; s++) {
        double sync[40], call[40];
        double answer[40];
        double *answers = answer;
        __block BOOL main_thread = NO;
        for (int i = 0; i < 40; i++) {
            NSString *text = block(sizes[s], s * 1000 + i);
            double before = CACurrentMediaTime();
            check(text, NSTextCheckingTypeSpelling);
            sync[i] = (CACurrentMediaTime() - before) * 1000;
        }
        for (int i = 0; i < 40; i++) {
            NSString *text = block(sizes[s], s * 1000 + 500 + i);
            __block BOOL done = NO;
            double before = CACurrentMediaTime();
            [checker requestCheckingOfString:text range:NSMakeRange(0, text.length) types:NSTextCheckingTypeSpelling
                                     options:nil inSpellDocumentWithTag:tag
                           completionHandler:^(NSInteger number, NSArray *results, NSOrthography *o, NSInteger words) {
                answers[i] = (CACurrentMediaTime() - before) * 1000;
                main_thread = NSThread.isMainThread;
                done = YES;
            }];
            call[i] = (CACurrentMediaTime() - before) * 1000;
            while (!done) pump(0.001);
        }
        qsort(sync, 40, sizeof(double), compare);
        qsort(call, 40, sizeof(double), compare);
        qsort(answer, 40, sizeof(double), compare);
        printf("  %d words: checkString median %.2f, slowest %.2f ms; request returns in %.3f (slowest %.3f), "
               "answers in %.2f (slowest %.2f) ms, on %s\n", sizes[s], sync[20], sync[39], call[20], call[39],
               answer[20], answer[39], main_thread ? "the main thread" : "another thread");
    }
}

static void threads(void) {
    NSArray *words = @[@"recieve", @"anothr", @"wrod", @"freind", @"seperate"];
    NSString *(^correct)(NSString *) = ^(NSString *word) {
        return [checker correctionForWordRange:NSMakeRange(0, word.length) inString:word language:@"en"
                        inSpellDocumentWithTag:tag] ?: @"none";
    };
    NSMutableArray *expected = [NSMutableArray array];
    for (NSString *word in words) [expected addObject:correct(word)];
    __block int differing = 0;
    __block BOOL done = NO;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        for (int i = 0; i < 1000; i++) differing += ![correct(words[i % 5]) isEqual:expected[i % 5]];
        done = YES;
    });
    int checks = 0;
    double slowest = 0;
    while (!done) {
        double before = CACurrentMediaTime();
        check(block(10, checks++), NSTextCheckingTypeSpelling);
        slowest = MAX(slowest, CACurrentMediaTime() - before);
        pump(0.001);
    }
    printf("  1000 corrections off the main thread, %d differing, beside %d checks on it, the slowest %.2f ms\n",
           differing, checks, slowest * 1000);
}

static void settings(void) {
    printf("  language %s, identifies by itself %d\n", checker.language.UTF8String, checker.automaticallyIdentifiesLanguages);
    printf("  text replacement %d, spelling correction %d, quotes %d, dashes %d, capitals %d, full stop %d\n",
           NSSpellChecker.automaticTextReplacementEnabled, NSSpellChecker.automaticSpellingCorrectionEnabled,
           NSSpellChecker.automaticQuoteSubstitutionEnabled, NSSpellChecker.automaticDashSubstitutionEnabled,
           NSSpellChecker.automaticCapitalizationEnabled, NSSpellChecker.automaticPeriodSubstitutionEnabled);
    printf("  person's text replacements: %lu\n", checker.userReplacementsDictionary.count);
    NSTextView *view = [[NSTextView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)];
    printf("  a new NSTextView checks while typing %d, corrects %d, quotes %d, dashes %d, replaces %d\n",
           view.continuousSpellCheckingEnabled, view.automaticSpellingCorrectionEnabled,
           view.automaticQuoteSubstitutionEnabled, view.automaticDashSubstitutionEnabled,
           view.automaticTextReplacementEnabled);
    for (NSString *key in @[@"NSAllowContinuousSpellChecking", @"CheckSpellingWhileTyping", @"WebContinuousSpellCheckingEnabled",
                            @"NSAutomaticSpellingCorrectionEnabled", @"NSAutomaticQuoteSubstitutionEnabled",
                            @"NSAutomaticDashSubstitutionEnabled", @"NSAutomaticCapitalizationEnabled",
                            @"NSAutomaticPeriodSubstitutionEnabled", @"NSAutomaticTextReplacementEnabled"]) {
        id everywhere = [[NSUserDefaults standardUserDefaults] persistentDomainForName:NSGlobalDomain][key];
        id here = [[NSUserDefaults standardUserDefaults] objectForKey:key];
        printf("  %s: for every app %s, as this process sees it %s\n", key.UTF8String,
               [everywhere description].UTF8String ?: "unset", [here description].UTF8String ?: "unset");
    }
}

static void typing(void) {
    [NSApplication sharedApplication];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 400, 300) styleMask:0
                                                     backing:NSBackingStoreBuffered defer:YES];
    for (NSString *text in @[@"he said \"hi\" and it's ", @"one -- two ", @"teh cat ", @"end  next ", @"hello. world ",
                             @"dont go ", @"- item ", @"i recieve "]) {
        NSTextView *view = [[NSTextView alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)];
        view.continuousSpellCheckingEnabled = YES;
        window.contentView = view;
        [window makeFirstResponder:view];
        [text enumerateSubstringsInRange:NSMakeRange(0, text.length) options:NSStringEnumerationByComposedCharacterSequences
                              usingBlock:^(NSString *character, NSRange a, NSRange b, BOOL *stop) {
            [view insertText:character replacementRange:NSMakeRange(NSNotFound, 0)];
            pump(0.05);
        }];
        pump(0.5);
        printf("  NSTextView: \"%s\" -> \"%s\"\n", text.UTF8String, view.string.UTF8String);
    }
}

int main(int count, char **arguments) {
    @autoreleasepool {
        checker = [NSSpellChecker sharedSpellChecker];
        tag = [NSSpellChecker uniqueSpellDocumentTag];
        for (int i = 1; i < count; i++) {
            NSString *asked = @(arguments[i]);
            if ([asked hasPrefix:@"-"]) { i++; continue; }
            printf("%s\n", arguments[i]);
            if ([asked isEqual:@"answers"]) answers();
            if ([asked isEqual:@"replacements"]) replacements();
            if ([asked isEqual:@"capitals"]) capitals();
            if ([asked isEqual:@"times"]) times();
            if ([asked isEqual:@"threads"]) threads();
            if ([asked isEqual:@"settings"]) settings();
            if ([asked isEqual:@"typing"]) typing();
        }
        [checker closeSpellDocumentWithTag:tag];
    }
}
