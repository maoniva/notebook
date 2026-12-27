// A paged UIScrollView of three pages as wide as the screen, resting on the middle one. For each swipe it adds to
// Documents/paging.txt, as each happens, with times on the system's clock in seconds:
//   finger <down|move|up|cancel> <when the finger did it> <when the app was told> <x>
//   offset <refresh> <content offset x>        at each refresh of the screen
//   release <time> pan=<velocity of the pan, points a second> given=<velocity UIKit gives the delegate, points a
//           millisecond> offset=<content offset x> target=<content offset x it will rest at>
//   settled <time> <content offset x>
// A second after it settles it goes back to the middle page.
#import <UIKit/UIKit.h>

@interface FingerWatch : UIGestureRecognizer
@property(nonatomic, copy) void (^seen)(NSString *phase, UITouch *touch);
@end

@implementation FingerWatch
- (void)tell:(NSString *)phase of:(NSSet<UITouch *> *)touches {
  for (UITouch *touch in touches) self.seen(phase, touch);
}
- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event { [self tell:@"down" of:touches]; }
- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event { [self tell:@"move" of:touches]; }
- (void)touchesEnded:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
  [self tell:@"up" of:touches];
  self.state = UIGestureRecognizerStateFailed;
}
- (void)touchesCancelled:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
  [self tell:@"cancel" of:touches];
  self.state = UIGestureRecognizerStateFailed;
}
- (BOOL)canPreventGestureRecognizer:(UIGestureRecognizer *)other { return NO; }
- (BOOL)canBePreventedByGestureRecognizer:(UIGestureRecognizer *)other { return NO; }
@end

@interface Probe : UIResponder <UIApplicationDelegate, UIScrollViewDelegate>
@property(nonatomic, strong) UIWindow *window;
@property(nonatomic, strong) UIScrollView *pages;
@property(nonatomic, strong) NSFileHandle *log;
@end

@implementation Probe

- (BOOL)application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)options {
  NSString *documents = NSSearchPathForDirectoriesInDomains(NSDocumentDirectory, NSUserDomainMask, YES).firstObject;
  NSString *path = [documents stringByAppendingPathComponent:@"paging.txt"];
  [NSFileManager.defaultManager createFileAtPath:path contents:nil attributes:nil];
  self.log = [NSFileHandle fileHandleForWritingAtPath:path];
  CGRect screen = UIScreen.mainScreen.bounds;
  self.window = [[UIWindow alloc] initWithFrame:screen];
  UIViewController *controller = [[UIViewController alloc] init];
  self.pages = [[UIScrollView alloc] initWithFrame:screen];
  self.pages.contentInsetAdjustmentBehavior = UIScrollViewContentInsetAdjustmentNever;
  self.pages.pagingEnabled = YES;
  self.pages.delegate = self;
  self.pages.contentSize = CGSizeMake(screen.size.width * 3, screen.size.height);
  for (int page = 0; page < 3; page++) {
    UIView *view = [[UIView alloc] initWithFrame:CGRectOffset(screen, screen.size.width * page, 0)];
    view.backgroundColor = [UIColor colorWithHue:page / 3.0 saturation:0.3 brightness:1 alpha:1];
    [self.pages addSubview:view];
  }
  [controller.view addSubview:self.pages];
  self.window.rootViewController = controller;
  [self.window makeKeyAndVisible];
  self.pages.contentOffset = CGPointMake(screen.size.width, 0);
  FingerWatch *watch = [[FingerWatch alloc] init];
  watch.cancelsTouchesInView = NO;
  watch.delaysTouchesEnded = NO;
  __weak Probe *probe = self;
  watch.seen = ^(NSString *phase, UITouch *touch) {
    [probe write:[NSString stringWithFormat:@"finger %@ %.4f %.4f %.2f", phase, touch.timestamp, CACurrentMediaTime(),
                                            [touch locationInView:nil].x]];
  };
  [self.window addGestureRecognizer:watch];
  CADisplayLink *link = [CADisplayLink displayLinkWithTarget:self selector:@selector(refresh:)];
  [link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
  return YES;
}

- (void)write:(NSString *)line {
  [self.log writeData:[[line stringByAppendingString:@"\n"] dataUsingEncoding:NSUTF8StringEncoding]];
}

- (void)refresh:(CADisplayLink *)link {
  if (self.pages.isTracking || self.pages.isDragging || self.pages.isDecelerating) {
    [self write:[NSString stringWithFormat:@"offset %.4f %.3f", link.timestamp, self.pages.contentOffset.x]];
  }
}

- (void)scrollViewWillEndDragging:(UIScrollView *)scrollView
                     withVelocity:(CGPoint)velocity
              targetContentOffset:(inout CGPoint *)target {
  [self write:[NSString stringWithFormat:@"release %.4f pan=%.1f given=%.4f offset=%.3f target=%.3f",
                                         CACurrentMediaTime(), [scrollView.panGestureRecognizer velocityInView:nil].x,
                                         velocity.x, scrollView.contentOffset.x, target->x]];
}

- (void)scrollViewDidEndDragging:(UIScrollView *)scrollView willDecelerate:(BOOL)decelerate {
  if (!decelerate) [self settled];
}

- (void)scrollViewDidEndDecelerating:(UIScrollView *)scrollView { [self settled]; }

- (void)settled {
  [self write:[NSString stringWithFormat:@"settled %.4f %.3f", CACurrentMediaTime(), self.pages.contentOffset.x]];
  dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
    self.pages.contentOffset = CGPointMake(self.pages.bounds.size.width, 0);
  });
}

@end

int main(int argc, char *argv[]) {
  @autoreleasepool {
    return UIApplicationMain(argc, argv, nil, NSStringFromClass([Probe class]));
  }
}
