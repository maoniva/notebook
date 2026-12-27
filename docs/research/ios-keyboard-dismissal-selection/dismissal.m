// A UITextView that fills the screen above the keyboard's reach, long enough to scroll, whose keyboard a drag of the
// text lowers: interactively, or at once with PROBE_DISMISS=onDrag. It answers commands that run.sh writes to
// Documents/command.txt:
//   caret <location>            makes the text view first responder and places the caret, and writes the point it is
//                               at to point.txt
//   range <location> <length>   selects a range the same way, and writes the middle of its first line
//   resign | become             takes first responder from the text view, or gives it back
//   mark <words>                writes the words into the log
// Whenever any of it changes, checked at each refresh of the screen, it adds a line to Documents/log.txt: the time,
// whether the text view is first responder, its selected range, the keyboard's top by the keyboard layout guide, the
// text's content offset, and every view in the app's windows whose class names a caret, a handle, a highlight or a
// menu and which shows, with its opacity. The delegate's and the keyboard's own calls are logged as they come.
#import <UIKit/UIKit.h>

@interface Probe : UIResponder <UIApplicationDelegate, UITextViewDelegate>
@property(nonatomic, strong) UIWindow *window;
@property(nonatomic, strong) UITextView *textView;
@property(nonatomic, strong) UIView *aboveKeyboard;
@property(nonatomic, strong) NSFileHandle *log;
@property(nonatomic, copy) NSString *documents;
@property(nonatomic, copy) NSString *before;
@end

static BOOL interesting(NSString *name) {
  for (NSString *ending in @[ @"SelectionHighlightView", @"LollipopView", @"TextCursorView", @"EditMenuListView" ]) {
    if ([name hasSuffix:ending]) return YES;
  }
  return NO;
}

@implementation Probe

- (BOOL)application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)options {
  self.documents = NSSearchPathForDirectoriesInDomains(NSDocumentDirectory, NSUserDomainMask, YES).firstObject;
  NSString *path = [self.documents stringByAppendingPathComponent:@"log.txt"];
  [NSFileManager.defaultManager createFileAtPath:path contents:nil attributes:nil];
  self.log = [NSFileHandle fileHandleForWritingAtPath:path];
  CGRect screen = UIScreen.mainScreen.bounds;
  self.window = [[UIWindow alloc] initWithFrame:screen];
  UIViewController *controller = [[UIViewController alloc] init];
  controller.view.backgroundColor = UIColor.whiteColor;
  self.textView = [[UITextView alloc] initWithFrame:CGRectMake(0, 62, screen.size.width, screen.size.height - 62)];
  self.textView.font = [UIFont systemFontOfSize:20];
  self.textView.alwaysBounceVertical = YES;
  self.textView.delegate = self;
  BOOL onDrag = [NSProcessInfo.processInfo.environment[@"PROBE_DISMISS"] isEqualToString:@"onDrag"];
  self.textView.keyboardDismissMode =
      onDrag ? UIScrollViewKeyboardDismissModeOnDrag : UIScrollViewKeyboardDismissModeInteractive;
  NSMutableArray<NSString *> *lines = [NSMutableArray array];
  for (int line = 1; line <= 80; line++) [lines addObject:[NSString stringWithFormat:@"Line %02d holds plain words", line]];
  self.textView.text = [lines componentsJoinedByString:@"\n"];
  [controller.view addSubview:self.textView];
  self.aboveKeyboard = [[UIView alloc] init];
  self.aboveKeyboard.translatesAutoresizingMaskIntoConstraints = NO;
  self.aboveKeyboard.userInteractionEnabled = NO;
  [controller.view addSubview:self.aboveKeyboard];
  UILayoutGuide *guide = controller.view.keyboardLayoutGuide;
  [NSLayoutConstraint activateConstraints:@[
    [self.aboveKeyboard.topAnchor constraintEqualToAnchor:controller.view.topAnchor],
    [self.aboveKeyboard.bottomAnchor constraintEqualToAnchor:guide.topAnchor],
    [self.aboveKeyboard.leadingAnchor constraintEqualToAnchor:controller.view.leadingAnchor],
    [self.aboveKeyboard.widthAnchor constraintEqualToConstant:1],
  ]];
  self.window.rootViewController = controller;
  [self.window makeKeyAndVisible];
  for (NSString *name in @[ UIKeyboardWillShowNotification, UIKeyboardDidShowNotification, UIKeyboardWillHideNotification,
                            UIKeyboardDidHideNotification ]) {
    [NSNotificationCenter.defaultCenter addObserverForName:name object:nil queue:nil usingBlock:^(NSNotification *note) {
      [self write:[@"call " stringByAppendingString:note.name]];
    }];
  }
  CADisplayLink *link = [CADisplayLink displayLinkWithTarget:self selector:@selector(refresh:)];
  [link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
  return YES;
}

- (void)write:(NSString *)line {
  NSString *timed = [NSString stringWithFormat:@"%.3f %@\n", CACurrentMediaTime(), line];
  [self.log writeData:[timed dataUsingEncoding:NSUTF8StringEncoding]];
}

- (void)textViewDidBeginEditing:(UITextView *)textView { [self write:@"call didBeginEditing"]; }
- (void)textViewDidEndEditing:(UITextView *)textView { [self write:@"call didEndEditing"]; }
- (void)textViewDidChangeSelection:(UITextView *)textView {
  [self write:[@"call didChangeSelection " stringByAppendingString:NSStringFromRange(textView.selectedRange)]];
}

- (void)refresh:(CADisplayLink *)link {
  [self obey];
  NSMutableArray<NSString *> *views = [NSMutableArray array];
  for (UIWindow *window in self.window.windowScene.windows) [self collect:window into:views];
  CALayer *shown = self.aboveKeyboard.layer.presentationLayer ?: self.aboveKeyboard.layer;
  NSString *now = [NSString
      stringWithFormat:@"state first=%d range=%@ keyboard-top=%.0f offset=%.0f views=[%@]", self.textView.isFirstResponder,
                       NSStringFromRange(self.textView.selectedRange), CGRectGetMaxY(shown.frame),
                       self.textView.contentOffset.y, [views componentsJoinedByString:@", "]];
  if ([now isEqualToString:self.before]) return;
  self.before = now;
  [self write:now];
}

- (void)collect:(UIView *)view into:(NSMutableArray<NSString *> *)views {
  if (view.hidden || view.alpha == 0) return;
  NSString *name = NSStringFromClass([view class]);
  if (interesting(name)) {
    CALayer *shown = view.layer.presentationLayer ?: view.layer;
    [views addObject:[NSString stringWithFormat:@"%@ %.1f", name, shown.opacity]];
  }
  for (UIView *subview in view.subviews) [self collect:subview into:views];
}

- (void)obey {
  NSString *path = [self.documents stringByAppendingPathComponent:@"command.txt"];
  NSString *command = [NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
  if (command == nil) return;
  [NSFileManager.defaultManager removeItemAtPath:path error:nil];
  [self write:[@"command " stringByAppendingString:command]];
  NSArray<NSString *> *words = [command componentsSeparatedByString:@" "];
  NSString *verb = words.firstObject;
  if ([verb isEqualToString:@"resign"]) {
    [self.textView resignFirstResponder];
  } else if ([verb isEqualToString:@"become"]) {
    [self.textView becomeFirstResponder];
  } else if ([verb isEqualToString:@"caret"] || [verb isEqualToString:@"range"]) {
    [self.textView becomeFirstResponder];
    NSInteger length = words.count > 2 ? words[2].integerValue : 0;
    self.textView.selectedRange = NSMakeRange(words[1].integerValue, length);
    UITextRange *range = self.textView.selectedTextRange;
    CGRect rect = range.isEmpty ? [self.textView caretRectForPosition:range.start]
                                : [self.textView selectionRectsForRange:range].firstObject.rect;
    rect = [self.textView convertRect:rect toView:nil];
    [[NSString stringWithFormat:@"%.1f,%.1f", CGRectGetMidX(rect), CGRectGetMidY(rect)]
        writeToFile:[self.documents stringByAppendingPathComponent:@"point.txt"]
         atomically:YES
           encoding:NSUTF8StringEncoding
              error:nil];
  }
}

@end

int main(int argc, char *argv[]) {
  @autoreleasepool {
    return UIApplicationMain(argc, argv, nil, NSStringFromClass([Probe class]));
  }
}
