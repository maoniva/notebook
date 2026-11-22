// Shows iOS's edit menu over a selection in a plain UITextView, and records how it appears and goes away: every
// animation Core Animation runs on the menu's layers, with its key path, values, duration, timing curve or spring,
// and, each display frame, the presentation layer's transform, opacity, anchor point and frame of every view the
// menu added to the window. It shows and dismisses the menu three times: below the selection's middle, above it,
// and below a point near the text view's left edge. Then it writes the log to Documents/log.txt and exits.
#import <QuartzCore/QuartzCore.h>
#import <UIKit/UIKit.h>

@interface Probe : UIResponder <UIApplicationDelegate, UIEditMenuInteractionDelegate>
@property(nonatomic, strong) UIWindow *window;
@property(nonatomic, strong) UITextView *textView;
@property(nonatomic, strong) UIEditMenuInteraction *menuInteraction;
@property(nonatomic, strong) CADisplayLink *displayLink;
@property(nonatomic, strong) NSMutableString *log;
@property(nonatomic, strong) NSHashTable<UIView *> *viewsBefore;
@property(nonatomic, strong) NSMutableSet<NSString *> *animationsSeen;
@property(nonatomic) CFTimeInterval markTime;
@end

static NSString *describeTiming(CAMediaTimingFunction *function) {
  if (function == nil) return @"linear(nil)";
  float c1[2], c2[2];
  [function getControlPointAtIndex:1 values:c1];
  [function getControlPointAtIndex:2 values:c2];
  return [NSString stringWithFormat:@"bezier(%.3f,%.3f,%.3f,%.3f)", c1[0], c1[1], c2[0], c2[1]];
}

static NSString *describeAnimation(CAAnimation *animation) {
  NSMutableString *text = [NSMutableString stringWithFormat:@"%@ dur=%.4f begin=%.4f speed=%.2f timing=%@",
                                                            NSStringFromClass([animation class]), animation.duration,
                                                            animation.beginTime, animation.speed,
                                                            describeTiming(animation.timingFunction)];
  if ([animation isKindOfClass:[CAPropertyAnimation class]]) {
    CAPropertyAnimation *property = (CAPropertyAnimation *)animation;
    [text appendFormat:@" keyPath=%@ additive=%d", property.keyPath, property.additive];
  }
  if ([animation isKindOfClass:[CABasicAnimation class]]) {
    CABasicAnimation *basic = (CABasicAnimation *)animation;
    [text appendFormat:@" from=%@ to=%@ by=%@", basic.fromValue, basic.toValue, basic.byValue];
  }
  if ([animation isKindOfClass:[CASpringAnimation class]]) {
    CASpringAnimation *spring = (CASpringAnimation *)animation;
    [text appendFormat:@" mass=%.3f stiffness=%.3f damping=%.3f velocity=%.3f settling=%.4f", spring.mass,
                       spring.stiffness, spring.damping, spring.initialVelocity, spring.settlingDuration];
  }
  if ([animation isKindOfClass:[CAKeyframeAnimation class]]) {
    CAKeyframeAnimation *keyframes = (CAKeyframeAnimation *)animation;
    [text appendFormat:@" values=%@ keyTimes=%@", keyframes.values, keyframes.keyTimes];
  }
  if ([animation isKindOfClass:[CAAnimationGroup class]]) {
    for (CAAnimation *inner in ((CAAnimationGroup *)animation).animations) {
      [text appendFormat:@"\n      inner: %@", describeAnimation(inner)];
    }
  }
  return text;
}

@implementation Probe

- (BOOL)application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)options {
  self.log = [NSMutableString string];
  self.animationsSeen = [NSMutableSet set];
  self.window = [[UIWindow alloc] initWithFrame:UIScreen.mainScreen.bounds];
  UIViewController *controller = [[UIViewController alloc] init];
  controller.view.backgroundColor = UIColor.whiteColor;
  self.textView = [[UITextView alloc] initWithFrame:CGRectMake(20, 200, 350, 300)];
  self.textView.font = [UIFont systemFontOfSize:20];
  self.textView.text = @"The quick brown fox jumps over the lazy dog, and then it keeps on running across the field.";
  [controller.view addSubview:self.textView];
  self.window.rootViewController = controller;
  [self.window makeKeyAndVisible];
  self.menuInteraction = [[UIEditMenuInteraction alloc] initWithDelegate:self];
  [self.textView addInteraction:self.menuInteraction];
  self.displayLink = [CADisplayLink displayLinkWithTarget:self selector:@selector(sample:)];
  [self.displayLink addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
  dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.5 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
    [self.textView becomeFirstResponder];
    self.textView.selectedRange = NSMakeRange(10, 5);
  });
  for (int run = 0; run < 3; run++) {
    double start = 3.0 + run * 3.0;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(start * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
      [self present:run];
    });
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)((start + 1.5) * NSEC_PER_SEC)),
                   dispatch_get_main_queue(), ^{
                     [self mark:@"dismiss"];
                     [self.menuInteraction dismissMenu];
                   });
  }
  dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(12.0 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
    NSString *documents = NSSearchPathForDirectoriesInDomains(NSDocumentDirectory, NSUserDomainMask, YES).firstObject;
    [self.log writeToFile:[documents stringByAppendingPathComponent:@"log.txt"]
               atomically:YES
                 encoding:NSUTF8StringEncoding
                    error:nil];
    exit(0);
  });
  return YES;
}

- (void)present:(int)run {
  self.viewsBefore = [NSHashTable weakObjectsHashTable];
  [self collectViews:self.window into:self.viewsBefore];
  [self mark:[NSString stringWithFormat:@"present run %d", run]];
  UITextRange *range = self.textView.selectedTextRange;
  CGRect rect = [self.textView firstRectForRange:range];
  CGPoint source = CGPointMake(run == 2 ? 5.0 : CGRectGetMidX(rect), CGRectGetMinY(rect));
  [self.log appendFormat:@"source point in text view %@\n", NSStringFromCGPoint(source)];
  UIEditMenuConfiguration *configuration = [UIEditMenuConfiguration configurationWithIdentifier:nil
                                                                                    sourcePoint:source];
  if (run == 1) configuration.preferredArrowDirection = UIEditMenuArrowDirectionDown;
  [self.menuInteraction presentEditMenuWithConfiguration:configuration];
}

- (UIMenu *)editMenuInteraction:(UIEditMenuInteraction *)interaction
           menuForConfiguration:(UIEditMenuConfiguration *)configuration
               suggestedActions:(NSArray<UIMenuElement *> *)suggestedActions {
  return [UIMenu menuWithChildren:suggestedActions];
}

- (void)mark:(NSString *)what {
  self.markTime = CACurrentMediaTime();
  [self.log appendFormat:@"MARK %@ at %.4f\n", what, self.markTime];
}

- (void)collectViews:(UIView *)view into:(NSHashTable<UIView *> *)views {
  [views addObject:view];
  for (UIView *subview in view.subviews) [self collectViews:subview into:views];
}

- (void)sample:(CADisplayLink *)link {
  if (self.viewsBefore == nil) return;
  NSMutableArray<UIView *> *added = [NSMutableArray array];
  for (UIWindow *window in self.window.windowScene.windows) [self addedViewsUnder:window into:added];
  if (added.count == 0) return;
  [self.log appendFormat:@"frame t=%.4f since-mark=%.1fms target=%.4f\n", link.timestamp,
                         (CACurrentMediaTime() - self.markTime) * 1000.0, link.targetTimestamp];
  for (UIView *view in added) {
    CALayer *presented = view.layer.presentationLayer ?: view.layer;
    CATransform3D t = presented.transform;
    CGRect frameInWindow = [view.superview convertRect:view.frame toView:nil];
    [self.log appendFormat:@"  %@ %p alpha=%.4f opacity=%.4f scale=(%.4f,%.4f) t=(%.2f,%.2f) anchor=%@ bounds=%@ "
                           @"position=%@ inWindow=%@ affine=%@\n",
                           NSStringFromClass([view class]), view, view.alpha, presented.opacity, t.m11, t.m22,
                           t.m41, t.m42, NSStringFromCGPoint(presented.anchorPoint),
                           NSStringFromCGRect(presented.bounds), NSStringFromCGPoint(presented.position),
                           NSStringFromCGRect(frameInWindow), NSStringFromCGAffineTransform(view.transform)];
    for (NSString *key in view.layer.animationKeys) {
      CAAnimation *animation = [view.layer animationForKey:key];
      NSString *seen = [NSString stringWithFormat:@"%p/%@/%p", view.layer, key, animation];
      if ([self.animationsSeen containsObject:seen]) continue;
      [self.animationsSeen addObject:seen];
      [self.log appendFormat:@"    ANIM %@ on %@: %@\n", key, NSStringFromClass([view class]),
                             describeAnimation(animation)];
    }
  }
}

- (void)addedViewsUnder:(UIView *)view into:(NSMutableArray<UIView *> *)added {
  if (![self.viewsBefore containsObject:view]) [added addObject:view];
  for (UIView *subview in view.subviews) [self addedViewsUnder:subview into:added];
}

@end

int main(int argc, char *argv[]) {
  @autoreleasepool {
    return UIApplicationMain(argc, argv, nil, NSStringFromClass([Probe class]));
  }
}
