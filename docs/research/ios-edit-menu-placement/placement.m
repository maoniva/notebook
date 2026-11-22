// Shows a UITextView filling the screen, with a short line of text on each of its first lines, and answers commands
// that run.sh writes to Documents/command.txt: "select <location> <length>" selects that range and writes the point
// to tap on to Documents/point.txt (the middle of a one-line selection or of the caret, or a point on the selection's
// middle line), "locate" writes that point for the selection as it is, and "dump <name>"
// writes Documents/<name>.txt with the selection's rectangles, the caret's, the safe area, the keyboard's frame and
// the frame in the window of every view whose class names a menu, a handle, a knob or a selection. run.sh taps
// with idb, as a person does, so the menu that shows is the one UITextView itself shows, placed by UIKit.
#import <UIKit/UIKit.h>

@interface Probe : UIResponder <UIApplicationDelegate>
@property(nonatomic, strong) UIWindow *window;
@property(nonatomic, strong) UITextView *textView;
@property(nonatomic) CGRect keyboardFrame;
@property(nonatomic, copy) NSString *documents;
@end

static NSString *rectText(CGRect rect) {
  return [NSString stringWithFormat:@"x=%.2f y=%.2f w=%.2f h=%.2f bottom=%.2f", rect.origin.x, rect.origin.y,
                                    rect.size.width, rect.size.height, CGRectGetMaxY(rect)];
}

static BOOL interesting(NSString *name) {
  for (NSString *word in @[ @"Menu", @"Handle", @"Grabber", @"Knob", @"Selection", @"Range", @"Lollipop", @"Cursor",
                            @"Caret", @"Platter" ]) {
    if ([name rangeOfString:word].location != NSNotFound) return YES;
  }
  return NO;
}

@implementation Probe

- (BOOL)application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)options {
  self.documents = NSSearchPathForDirectoriesInDomains(NSDocumentDirectory, NSUserDomainMask, YES).firstObject;
  self.window = [[UIWindow alloc] initWithFrame:UIScreen.mainScreen.bounds];
  UIViewController *controller = [[UIViewController alloc] init];
  controller.view.backgroundColor = UIColor.whiteColor;
  CGRect screen = UIScreen.mainScreen.bounds;
  self.textView = [[UITextView alloc] initWithFrame:CGRectMake(0, 62, screen.size.width, screen.size.height - 62)];
  self.textView.contentInsetAdjustmentBehavior = UIScrollViewContentInsetAdjustmentNever;
  self.textView.scrollEnabled = NO;
  self.textView.font = [UIFont systemFontOfSize:NSProcessInfo.processInfo.environment[@"PROBE_FONT_SIZE"]
                                                    ? [NSProcessInfo.processInfo.environment[@"PROBE_FONT_SIZE"] doubleValue]
                                                    : 20];
  self.textView.textContainerInset = UIEdgeInsetsMake(0, 16, 0, 16);
  NSMutableArray<NSString *> *lines = [NSMutableArray array];
  for (int line = 1; line <= 24; line++) [lines addObject:[NSString stringWithFormat:@"Line %02d holds plain words", line]];
  self.textView.text = [lines componentsJoinedByString:@"\n"];
  [controller.view addSubview:self.textView];
  self.window.rootViewController = controller;
  [self.window makeKeyAndVisible];
  [NSNotificationCenter.defaultCenter addObserverForName:UIKeyboardDidChangeFrameNotification
                                                  object:nil
                                                   queue:nil
                                              usingBlock:^(NSNotification *note) {
                                                self.keyboardFrame =
                                                    [note.userInfo[UIKeyboardFrameEndUserInfoKey] CGRectValue];
                                              }];
  [NSTimer scheduledTimerWithTimeInterval:0.1
                                  repeats:YES
                                    block:^(NSTimer *timer) {
                                      [self poll];
                                    }];
  return YES;
}

- (void)poll {
  NSString *path = [self.documents stringByAppendingPathComponent:@"command.txt"];
  NSString *command = [NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
  if (command == nil) return;
  [NSFileManager.defaultManager removeItemAtPath:path error:nil];
  NSArray<NSString *> *words =
      [[command stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet]
          componentsSeparatedByString:@" "];
  if ([words.firstObject isEqualToString:@"select"]) {
    [self.textView becomeFirstResponder];
    self.textView.selectedRange = NSMakeRange([words[1] integerValue], [words[2] integerValue]);
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.3 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
      [self writePoint];
    });
  } else if ([words.firstObject isEqualToString:@"locate"]) {
    [self writePoint];
  } else if ([words.firstObject isEqualToString:@"dump"]) {
    [self dump:words[1]];
  }
}

- (CGRect)inWindow:(CGRect)rect {
  return [self.textView convertRect:rect toView:nil];
}

- (void)writePoint {
  UITextRange *range = self.textView.selectedTextRange;
  NSArray<UITextSelectionRect *> *rects = [self.textView selectionRectsForRange:range];
  CGRect rect;
  CGFloat x;
  if (range.isEmpty) {
    rect = [self inWindow:[self.textView caretRectForPosition:range.start]];
    x = CGRectGetMidX(rect);
  } else if (rects.count > 1) {
    rect = [self inWindow:rects[rects.count / 2].rect];
    x = rect.origin.x + 30;
  } else {
    rect = [self inWindow:rects.firstObject.rect];
    x = CGRectGetMidX(rect);
  }
  NSString *point = [NSString stringWithFormat:@"%.1f,%.1f", x, CGRectGetMidY(rect)];
  [point writeToFile:[self.documents stringByAppendingPathComponent:@"point.txt"]
          atomically:YES
            encoding:NSUTF8StringEncoding
               error:nil];
}

- (void)collect:(UIView *)view depth:(int)depth into:(NSMutableString *)text {
  NSString *name = NSStringFromClass([view class]);
  if (interesting(name)) {
    CGRect frame = [view.superview convertRect:view.frame toView:nil];
    [text appendFormat:@"view %@ %@ hidden=%d alpha=%.2f depth=%d\n", name, rectText(frame), view.hidden, view.alpha,
                       depth];
  }
  for (UIView *subview in view.subviews) [self collect:subview depth:depth + 1 into:text];
}

- (void)dump:(NSString *)name {
  NSMutableString *text = [NSMutableString string];
  UITextRange *range = self.textView.selectedTextRange;
  [text appendFormat:@"range %@\n", NSStringFromRange(self.textView.selectedRange)];
  [text appendFormat:@"safe %@\n", NSStringFromUIEdgeInsets(self.window.safeAreaInsets)];
  [text appendFormat:@"screen %@\n", NSStringFromCGRect(UIScreen.mainScreen.bounds)];
  [text appendFormat:@"keyboard %@\n", rectText(self.keyboardFrame)];
  [text appendFormat:@"font lineHeight=%.2f\n", self.textView.font.lineHeight];
  for (UITextSelectionRect *selection in [self.textView selectionRectsForRange:range]) {
    [text appendFormat:@"selection %@ start=%d end=%d\n", rectText([self inWindow:selection.rect]),
                       selection.containsStart, selection.containsEnd];
  }
  [text appendFormat:@"caret-start %@\n", rectText([self inWindow:[self.textView caretRectForPosition:range.start]])];
  [text appendFormat:@"caret-end %@\n", rectText([self inWindow:[self.textView caretRectForPosition:range.end]])];
  for (UIWindow *window in self.window.windowScene.windows) {
    [text appendFormat:@"window %@ level=%.0f\n", NSStringFromClass([window class]), window.windowLevel];
    [self collect:window depth:0 into:text];
  }
  [text writeToFile:[self.documents stringByAppendingPathComponent:[name stringByAppendingString:@".txt"]]
         atomically:YES
           encoding:NSUTF8StringEncoding
              error:nil];
}

@end

int main(int argc, char *argv[]) {
  @autoreleasepool {
    return UIApplicationMain(argc, argv, nil, NSStringFromClass([Probe class]));
  }
}
