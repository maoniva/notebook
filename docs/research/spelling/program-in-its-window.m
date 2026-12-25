// Loaded into Notebook's own program on the Mac, on a stand-in library, to see what a person sees of spelling there with
// the system's checker: it types, right-clicks and chooses menu bar items through the calls AppKit makes, writes down
// the text and the menu bar after each, and saves pictures of the program's own window. It learns no word. The person's
// switches are not changed: those it tries are set for this process alone, in AppKit's domain for the command line.
// program-in-its-window.sh builds and runs it.
#import <AppKit/AppKit.h>
#import <dlfcn.h>

typedef CGImageRef (*WindowPicture)(CGRect, uint32_t, uint32_t, uint32_t);
static NSString *folder;
static NSWindow *window;
static NSView<NSTextInputClient> *view;

static void on_main(void (^act)(void)) {
    dispatch_sync(dispatch_get_main_queue(), act);
    [NSThread sleepForTimeInterval:1.2];
}

static NSString *text(void) {
    return [view attributedSubstringForProposedRange:NSMakeRange(0, 10000) actualRange:NULL].string ?: @"";
}

static void say_text(const char *step) {
    on_main(^{
        NSRange selected = view.selectedRange;
        printf("%s: \"%s\", selected %lu+%lu\n", step,
               [text() stringByReplacingOccurrencesOfString:@"\n" withString:@" / "].UTF8String,
               selected.location, selected.length);
    });
}

static NSMenuItem *item(NSMenu *menu, NSString *title) {
    for (NSMenuItem *each in menu.itemArray) {
        if ([each.title isEqualToString:title]) return each;
        NSMenuItem *inside = each.submenu ? item(each.submenu, title) : nil;
        if (inside) return inside;
    }
    return nil;
}

static void choose(NSString *title) {
    on_main(^{
        NSMenuItem *chosen = item(NSApp.mainMenu, title);
        printf("choose %s: %s\n", title.UTF8String, chosen ? "sent" : "NOT FOUND");
        if (chosen) [chosen.menu performActionForItemAtIndex:[chosen.menu indexOfItem:chosen]];
    });
}

static void say_edit_menu(const char *step) {
    on_main(^{
        NSMenu *edit = item(NSApp.mainMenu, @"Undo").menu;
        NSMenuItem *last = edit.itemArray.lastObject;
        printf("%s: Edit ends with \"%s\":", step, last.title.UTF8String);
        for (NSMenuItem *each in last.submenu.itemArray)
            printf(" [%s] %s;", each.state == NSControlStateValueOn ? "x" : " ", each.title.UTF8String);
        printf("\n");
    });
}

static void picture(NSString *name) {
    on_main(^{
        WindowPicture take = (WindowPicture)dlsym(RTLD_DEFAULT, "CGWindowListCreateImage");
        CGImageRef image = take ? take(CGRectNull, kCGWindowListOptionIncludingWindow, (uint32_t)window.windowNumber,
                                       kCGWindowImageBoundsIgnoreFraming)
                                : NULL;
        if (!image) { printf("no picture %s\n", name.UTF8String); return; }
        NSBitmapImageRep *pixels = [[NSBitmapImageRep alloc] initWithCGImage:image];
        [[pixels representationUsingType:NSBitmapImageFileTypePNG properties:@{}]
            writeToFile:[folder stringByAppendingFormat:@"/%@.png", name] atomically:YES];
        CGImageRelease(image);
    });
}

static void type(NSString *typed) {
    [typed enumerateSubstringsInRange:NSMakeRange(0, typed.length)
                              options:NSStringEnumerationByComposedCharacterSequences
                           usingBlock:^(NSString *key, NSRange range, NSRange enclosing, BOOL *stop) {
        dispatch_sync(dispatch_get_main_queue(), ^{
            [view insertText:key replacementRange:NSMakeRange(NSNotFound, 0)];
        });
        [NSThread sleepForTimeInterval:0.15];
    }];
    [NSThread sleepForTimeInterval:1.0];
}

static void command(SEL selector) {
    on_main(^{ [view doCommandBySelector:selector]; });
}

static void press_key(NSString *characters, unsigned short code) {
    on_main(^{
        for (int released = 0; released < 2; released++) {
            NSEvent *event = [NSEvent keyEventWithType:released ? NSEventTypeKeyUp : NSEventTypeKeyDown
                                              location:NSZeroPoint modifierFlags:0
                                             timestamp:NSProcessInfo.processInfo.systemUptime
                                          windowNumber:window.windowNumber context:nil characters:characters
                           charactersIgnoringModifiers:characters isARepeat:NO keyCode:code];
            released ? [view keyUp:event] : [view keyDown:event];
        }
    });
}

static void press(NSString *word, BOOL right) {
    on_main(^{
        NSRange at = [text() rangeOfString:word];
        if (at.location == NSNotFound) { printf("no word %s\n", word.UTF8String); return; }
        NSRect place = [view firstRectForCharacterRange:at actualRange:NULL];
        NSPoint point = [window convertPointFromScreen:NSMakePoint(NSMidX(place), NSMidY(place))];
        for (int released = 0; released < 2; released++) {
            NSEventType kind = right ? (released ? NSEventTypeRightMouseUp : NSEventTypeRightMouseDown)
                                     : (released ? NSEventTypeLeftMouseUp : NSEventTypeLeftMouseDown);
            NSEvent *event = [NSEvent mouseEventWithType:kind location:point modifierFlags:0
                                               timestamp:NSProcessInfo.processInfo.systemUptime
                                            windowNumber:window.windowNumber context:nil eventNumber:0 clickCount:1
                                                pressure:released ? 0 : 1];
            if (right) released ? [view rightMouseUp:event] : [view rightMouseDown:event];
            else released ? [view mouseUp:event] : [view mouseDown:event];
        }
    });
}

static void switches(BOOL corrected) {
    NSMutableDictionary *set = [[NSUserDefaults.standardUserDefaults volatileDomainForName:NSArgumentDomain] mutableCopy];
    for (NSString *kind in @[@"QuoteSubstitution", @"DashSubstitution", @"Capitalization", @"PeriodSubstitution",
                             @"TextReplacement"])
        set[[NSString stringWithFormat:@"NSAutomatic%@Enabled", kind]] = @YES;
    set[@"NSAutomaticSpellingCorrectionEnabled"] = @(corrected);
    [NSUserDefaults.standardUserDefaults setVolatileDomain:set forName:NSArgumentDomain];
}

static void change_corrected_words(BOOL corrected) {
    on_main(^{
        switches(corrected);
        [NSNotificationCenter.defaultCenter
            postNotificationName:NSSpellCheckerDidChangeAutomaticSpellingCorrectionNotification object:nil];
    });
}

static void typed_and_undone(NSString *typed) {
    type(typed);
    say_text([NSString stringWithFormat:@"typed %@", typed].UTF8String);
    choose(@"Undo");
    say_text("  after one Undo");
    command(@selector(moveToEndOfDocument:));
    command(@selector(insertNewline:));
}

static void run(void) {
    [NSThread sleepForTimeInterval:3];
    __block BOOL ready = NO;
    on_main(^{
        for (NSWindow *each in NSApp.windows)
            if ([each.firstResponder conformsToProtocol:@protocol(NSTextInputClient)]) window = each;
        view = (NSView<NSTextInputClient> *)window.firstResponder;
        ready = view != nil;
        if (ready) [(id<NSWindowDelegate>)window.delegate
            windowDidBecomeKey:[NSNotification notificationWithName:NSWindowDidBecomeKeyNotification object:window]];
    });
    if (!ready) { printf("no view that takes text\n"); on_main(^{ [NSApp terminate:nil]; }); return; }
    say_text("at launch");
    say_edit_menu("with corrected words off");
    picture(@"underlined");
    press(@"recieve", YES);
    picture(@"menu-of-suggestions");
    say_text("right-clicked recieve");
    press_key(@"\033", 53);
    say_text("  after Escape");
    press(@"recieve", YES);
    picture(@"menu-opened-again");
    press_key(@"\uF701", 125);
    picture(@"first-suggestion-lit");
    press_key(@"\r", 36);
    say_text("the first suggestion chosen");
    choose(@"Undo");
    say_text("  after one Undo");
    press(@"word", YES);
    picture(@"toolbar-on-a-right-word");
    press_key(@"\033", 53);
    choose(@"Check Spelling While Typing");
    say_edit_menu("checking chosen");
    picture(@"checking-off");
    choose(@"Check Spelling While Typing");
    say_edit_menu("checking chosen again");
    picture(@"checking-on-again");

    command(@selector(moveToEndOfDocument:));
    command(@selector(insertNewline:));
    typed_and_undone(@"We saw teh ");
    change_corrected_words(YES);
    say_edit_menu("the platform's switch turned on");
    typed_and_undone(@"We saw teh ");
    typed_and_undone(@"so i'm ");
    typed_and_undone(@"He said \"");
    typed_and_undone(@"One -- ");
    typed_and_undone(@"The end  ");
    choose(@"Correct Spelling Automatically");
    say_edit_menu("correcting chosen");
    typed_and_undone(@"We saw teh ");
    change_corrected_words(NO);
    change_corrected_words(YES);
    say_edit_menu("the platform's switch turned off and on after a choice");
    picture(@"typed");
    printf("ENDED\n");
    on_main(^{ [NSApp terminate:nil]; });
}

__attribute__((constructor)) static void load(void) {
    const char *results = getenv("PROGRAM_WINDOW_RESULTS");
    if (!results) return;
    folder = @(results);
    setvbuf(stdout, NULL, _IOLBF, 0);
    switches(NO);
    [NSThread detachNewThreadWithBlock:^{ run(); }];
}
