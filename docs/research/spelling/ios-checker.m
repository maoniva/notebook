// Asks UITextChecker in the simulator what checker.m asks the Mac's checker. It learns no word. On the Mac:
// xcrun --sdk iphonesimulator clang -fobjc-arc -target arm64-apple-ios17.0-simulator -framework UIKit \
//   -framework QuartzCore ios-checker.m -o ios-checker && xcrun simctl spawn <udid> "$PWD/ios-checker"
#import <UIKit/UIKit.h>
#import <QuartzCore/QuartzCore.h>

static NSUInteger marks(UITextChecker *checker, NSString *text, NSString *language, BOOL shows) {
    NSUInteger from = 0, found = 0;
    while (from < text.length) {
        NSRange range = [checker rangeOfMisspelledWordInString:text range:NSMakeRange(0, text.length) startingAt:from
                                                          wrap:NO language:language];
        if (range.location == NSNotFound) break;
        if (shows) printf("    %lu+%lu '%s': %s\n", range.location, range.length,
                          [text substringWithRange:range].UTF8String,
                          [[checker guessesForWordRange:range inString:text language:language]
                              componentsJoinedByString:@", "].UTF8String);
        found++;
        from = NSMaxRange(range);
    }
    return found;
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

int main(void) {
    @autoreleasepool {
        UITextChecker *checker = [UITextChecker new];
        printf("languages %s; the person prefers %s\n", [UITextChecker.availableLanguages componentsJoinedByString:@" "].UTF8String,
               [NSLocale.preferredLanguages componentsJoinedByString:@" "].UTF8String);
        for (NSString *text in @[@"I recieve teh letter", @"teh", @"😀 recieve", @"see https://exampel.com/recieve and joe@exampel.com",
                                 @"HTTPX iPhnoe foo_barr", @"dont", @"Ich habe das Buch gelesen", @"well-knwon", @"xqzvk"]) {
            printf("  \"%s\"\n", text.UTF8String);
            marks(checker, text, @"en_US", YES);
        }
        [checker ignoreWord:@"recieve"];
        printf("after ignoring recieve: %lu, in another checker %lu\n", marks(checker, @"recieve", @"en_US", NO),
               marks([UITextChecker new], @"recieve", @"en_US", NO));
        int sizes[] = {10, 100, 1000};
        for (int s = 0; s < 3; s++) {
            int size = sizes[s];
            __block NSUInteger found = 0;
            dispatch_semaphore_t done = dispatch_semaphore_create(0);
            dispatch_async(dispatch_get_global_queue(0, 0), ^{
                double taken[20];
                UITextChecker *own = [UITextChecker new];
                for (int i = 0; i < 20; i++) {
                    NSString *text = block(size, s * 1000 + i);
                    double before = CACurrentMediaTime();
                    found += marks(own, text, @"en_US", NO);
                    taken[i] = (CACurrentMediaTime() - before) * 1000;
                }
                qsort(taken, 20, sizeof(double), compare);
                printf("%d words off the main thread: median %.2f, slowest %.2f ms, %lu marked in 20\n", size, taken[10], taken[19], found);
                dispatch_semaphore_signal(done);
            });
            dispatch_semaphore_wait(done, DISPATCH_TIME_FOREVER);
        }
    }
}
