// A probe loaded into the scenarios app (DYLD_INSERT_LIBRARIES), so that the app's own drawing, touches, list and
// swipe are the real ones. MENU_FROM says what opens the menus:
//   kit      the app, untouched; the probe only records
//   action   the app's own handling of the press, which the probe ends with `performPrimaryAction` on a UIButton over
//            the drawn one that takes no touches. MENU_ON=up (default) or down says at which end of the press
//   native   a UIButton over the drawn one that takes the touches itself
//   rows     a UIContextMenuInteraction on the note list's scroll view
//   hold     a finger held still on a row for 450 ms, just ahead of the kit's 500, timed on the app's side as the kit does it, then
//            `performPrimaryAction` on a UIButton put where the finger is
// With MENU_IMAGE set, the UIButton shows a glyph of its own in place of the drawn one.
// With MENU_VIEWS set, it writes every view a menu adds; without, only times, since walking the views costs time.
// MENU_BUTTON=x,y,width,height is the button's place in the window. It writes to standard error.
#import <QuartzCore/QuartzCore.h>
#import <UIKit/UIKit.h>
#import <objc/runtime.h>

static double unixMs(void) { return NSDate.date.timeIntervalSince1970 * 1000.0; }
static double ofMedia(double t) { return unixMs() - (CACurrentMediaTime() - t) * 1000.0; }
static void say(NSString *line) { fprintf(stderr, "probe: unix_ms=%.3f %s\n", unixMs(), line.UTF8String); }
static NSString *setting(const char *name, NSString *otherwise) {
  const char *value = getenv(name);
  return value ? @(value) : otherwise;
}

@interface MenuButton : UIButton
@property(nonatomic) BOOL takesTouches;
@end
@class MenuButton;
@interface Probe : NSObject <UIContextMenuInteractionDelegate>
@property(nonatomic, strong) NSString *from;
@property(nonatomic) BOOL onDown;
@property(nonatomic) CGRect place;
@property(nonatomic, strong) MenuButton *button;
@property(nonatomic, strong) UIWindow *window;
@property(nonatomic, strong) UIScrollView *list;
@property(nonatomic, strong) UIView *anchor;
@property(nonatomic, strong) NSHashTable<UIView *> *known;
@property(nonatomic) CFTimeInterval lastRefresh;
@property(nonatomic) CFTimeInterval watchUntil;
@property(nonatomic) BOOL pressHeld;
@property(nonatomic) BOOL awaitsRefresh;
@property(nonatomic) BOOL listsViews;
@property(nonatomic) CGPoint heldAt;
@property(nonatomic) int holdNumber;
@property(nonatomic) CGFloat listOffset;
@end

static Probe *probe;
static NSMutableDictionary<NSString *, NSValue *> *originals;

@implementation MenuButton
- (BOOL)pointInside:(CGPoint)point withEvent:(UIEvent *)event {
  return self.takesTouches && [super pointInside:point withEvent:event];
}
- (void)contextMenuInteraction:(UIContextMenuInteraction *)interaction
    willDisplayMenuForConfiguration:(UIContextMenuConfiguration *)configuration
                           animator:(id<UIContextMenuInteractionAnimating>)animator {
  say(@"menu will display");
  probe.awaitsRefresh = YES;
  [super contextMenuInteraction:interaction willDisplayMenuForConfiguration:configuration animator:animator];
  [animator addCompletion:^{ say(@"menu display animation complete"); }];
}
- (void)contextMenuInteraction:(UIContextMenuInteraction *)interaction
       willEndForConfiguration:(UIContextMenuConfiguration *)configuration
                      animator:(id<UIContextMenuInteractionAnimating>)animator {
  say(@"menu will end");
  [super contextMenuInteraction:interaction willEndForConfiguration:configuration animator:animator];
  [animator addCompletion:^{ say(@"menu end animation complete"); }];
}
- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
  probe.watchUntil = CACurrentMediaTime() + 6.0;
  say([NSString stringWithFormat:@"native button down touched_unix_ms=%.3f", ofMedia(event.timestamp)]);
  [super touchesBegan:touches withEvent:event];
}
@end


@implementation Probe
- (UIMenu *)menu {
  UIAction * (^item)(NSString *, UIMenuElementAttributes, BOOL) = ^(NSString *title, UIMenuElementAttributes attributes, BOOL ticked) {
    UIAction *action = [UIAction actionWithTitle:title image:nil identifier:nil handler:^(UIAction *chosen) {
      say([@"chosen: " stringByAppendingString:chosen.title]);
    }];
    action.attributes = attributes;
    action.state = ticked ? UIMenuElementStateOn : UIMenuElementStateOff;
    return action;
  };
  UIMenu *sort = [UIMenu menuWithTitle:@"" image:nil identifier:nil options:UIMenuOptionsDisplayInline
                              children:@[ item(@"Last edited", 0, YES), item(@"Created", 0, NO), item(@"Title", 0, NO) ]];
  UIMenu *submenu = [UIMenu menuWithTitle:@"Move to" children:@[ item(@"Notebook one", 0, NO), item(@"Notebook two", 0, NO) ]];
  return [UIMenu menuWithTitle:@"" children:@[ sort, submenu, item(@"Restore", UIMenuElementAttributesDisabled, NO),
                                               item(@"Delete", UIMenuElementAttributesDestructive, NO) ]];
}

- (void)watch { self.watchUntil = CACurrentMediaTime() + 6.0; }

- (void)openByAction {
  [self watch];
  double before = CACurrentMediaTime();
  [self.button performPrimaryAction];
  say([NSString stringWithFormat:@"performPrimaryAction took_ms=%.3f", (CACurrentMediaTime() - before) * 1000.0]);
}

// Answers whether the touch is the probe's, with the app's press cancelled.
- (void)touch:(NSSet<UITouch *> *)touches event:(UIEvent *)event view:(UIView *)view phase:(NSString *)phase original:(void (^)(void))original {
  UITouch *touch = touches.anyObject;
  CGPoint at = [touch locationInView:nil];
  BOOL inside = CGRectContainsPoint(self.place, at);
  if (![phase isEqual:@"moved"])
    say([NSString stringWithFormat:@"app %@ at=%.0f,%.0f on=%@ touched_unix_ms=%.3f", phase, at.x, at.y, object_getClass(view), ofMedia(touch.timestamp)]);
  if ([phase isEqual:@"began"]) [self watch];
  if ([self.from isEqual:@"hold"]) { [self follow:touches event:event view:view phase:phase at:at original:original]; return; }
  if (![self.from isEqual:@"action"]) { original(); return; }
  if ([phase isEqual:@"began"] && inside) {
    original();
    self.pressHeld = YES;
    if (self.onDown) [self openByAction];
    return;
  }
  if (self.pressHeld && ([phase isEqual:@"ended"] || [phase isEqual:@"cancelled"])) {
    self.pressHeld = NO;
    ((void (*)(id, SEL, id, id))[self cancelOriginal:view])(view, @selector(touchesCancelled:withEvent:), touches, event);
    if ([phase isEqual:@"ended"] && inside && !self.onDown) [self openByAction];
    return;
  }
  original();
}


- (void)follow:(NSSet<UITouch *> *)touches event:(UIEvent *)event view:(UIView *)view phase:(NSString *)phase at:(CGPoint)at original:(void (^)(void))original {
  if ([phase isEqual:@"began"] && at.y > 140 && at.x > 20) {
    self.pressHeld = YES;
    self.heldAt = at;
    int number = ++self.holdNumber;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.45 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
      if (!self.pressHeld || self.holdNumber != number) return;
      self.pressHeld = NO;
      say(@"finger held still");
      ((void (*)(id, SEL, id, id))[self cancelOriginal:view])(view, @selector(touchesCancelled:withEvent:), touches, event);
      self.button.frame = CGRectMake(at.x - 1, at.y - 1, 2, 2);
      [self openByAction];
    });
  } else if (![phase isEqual:@"moved"] || hypot(at.x - self.heldAt.x, at.y - self.heldAt.y) > 10) {
    self.pressHeld = NO;
  }
  original();
}

- (IMP)cancelOriginal:(UIView *)view {
  return (IMP)[originals[NSStringFromClass(object_getClass(view))] pointerValue];
}

- (void)take:(NSString *)className selector:(SEL)selector phase:(NSString *)phase {
  Class class = NSClassFromString(className);
  Method method = class_getInstanceMethod(class, selector);
  if (!method) { say([@"no method on " stringByAppendingString:className]); return; }
  IMP before = method_getImplementation(method);
  if ([phase isEqual:@"cancelled"]) originals[className] = [NSValue valueWithPointer:before];
  IMP after = imp_implementationWithBlock(^(UIView *view, NSSet *touches, UIEvent *event) {
    [probe touch:touches event:event view:view phase:phase original:^{
      ((void (*)(id, SEL, id, id))before)(view, selector, touches, event);
    }];
  });
  method_setImplementation(method, after);
}

- (void)takeTouchesOf:(NSString *)name {
  [self take:name selector:@selector(touchesBegan:withEvent:) phase:@"began"];
  [self take:name selector:@selector(touchesMoved:withEvent:) phase:@"moved"];
  [self take:name selector:@selector(touchesEnded:withEvent:) phase:@"ended"];
  [self take:name selector:@selector(touchesCancelled:withEvent:) phase:@"cancelled"];
}

- (UIView *)find:(NSString *)className under:(UIView *)view where:(BOOL (^)(UIView *))fits {
  if ([NSStringFromClass(view.class) isEqual:className] && fits(view)) return view;
  for (UIView *child in view.subviews) {
    UIView *found = [self find:className under:child where:fits];
    if (found) return found;
  }
  return nil;
}

- (void)start {
  for (UIWindowScene *scene in UIApplication.sharedApplication.connectedScenes)
    if ([scene isKindOfClass:UIWindowScene.class]) self.window = scene.windows.firstObject;
  if (!self.window) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC / 5), dispatch_get_main_queue(), ^{ [self start]; });
    return;
  }
  originals = [NSMutableDictionary dictionary];
  [self takeTouchesOf:@"HostTextInputView"];
  if ([@[ @"action", @"native", @"hold" ] containsObject:self.from]) {
    self.button = [MenuButton buttonWithType:UIButtonTypeCustom];
    self.button.frame = self.place;
    self.button.menu = [self menu];
    self.button.showsMenuAsPrimaryAction = YES;
    self.button.takesTouches = [self.from isEqual:@"native"];
    if (getenv("MENU_IMAGE")) {
      UIView *paper = [[UIView alloc] initWithFrame:self.place];
      paper.backgroundColor = [UIColor colorWithRed:0.996 green:0.996 blue:0.992 alpha:1];
      paper.userInteractionEnabled = NO;
      [self.window.rootViewController.view addSubview:paper];
      [self.button setImage:[UIImage systemImageNamed:@"line.3.horizontal.decrease"] forState:UIControlStateNormal];
      self.button.tintColor = UIColor.blackColor;
    }
    [self.window.rootViewController.view addSubview:self.button];
  }
  CADisplayLink *link = [CADisplayLink displayLinkWithTarget:self selector:@selector(refresh:)];
  [link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
  // After Core Animation's commit, which observes the end of a turn at 2,000,000.
  CFRunLoopObserverRef turnEnds = CFRunLoopObserverCreateWithHandler(NULL, kCFRunLoopBeforeWaiting | kCFRunLoopExit, true, 2000001, ^(CFRunLoopObserverRef observer, CFRunLoopActivity activity) {
    if (!self.awaitsRefresh) return;
    self.awaitsRefresh = NO;
    say(@"menu committed");
  });
  CFRunLoopAddObserver(CFRunLoopGetMain(), turnEnds, kCFRunLoopCommonModes);
  say([@"started, menus from " stringByAppendingString:self.from]);
}

- (void)attachRows {
  if (self.list) return;
  if (!originals[@"HostChildScrollView"] && NSClassFromString(@"HostChildScrollView")) [self takeTouchesOf:@"HostChildScrollView"];
  UIView *list = [self find:@"HostChildScrollView" under:self.window where:^BOOL(UIView *view) {
    return view.bounds.size.height > 400 && [view convertRect:view.bounds toView:nil].origin.x > -1;
  }];
  if (!list) return;
  self.list = (UIScrollView *)list;
  self.listOffset = self.list.contentOffset.y;
  if ([self.from isEqual:@"rows"]) {
    [list addInteraction:[[UIContextMenuInteraction alloc] initWithDelegate:self]];
    say([NSString stringWithFormat:@"rows interaction on %@", NSStringFromCGRect(list.frame)]);
  }
}

- (void)learn:(UIView *)view { [self.known addObject:view]; for (UIView *child in view.subviews) [self learn:child]; }
- (void)look:(UIView *)view depth:(int)depth opacity:(float)opacity {
  CALayer *shown = view.layer.presentationLayer ?: view.layer;
  opacity *= shown.opacity;
  if (![self.known containsObject:view]) {
    [self.known addObject:view];
    if (depth < 14) say([NSString stringWithFormat:@"new view %*s%@ frame=%@ opacity=%.3f", depth, "", view.class, NSStringFromCGRect([view convertRect:view.bounds toView:nil]), opacity]);
  }
  if ([NSStringFromClass(view.class) isEqual:@"_UIContextMenuListView"]) {
    CGRect place = [shown convertRect:shown.bounds toLayer:self.window.layer.presentationLayer];
    say([NSString stringWithFormat:@"list view opacity=%.4f x=%.1f y=%.1f w=%.1f h=%.1f", opacity, place.origin.x, place.origin.y, place.size.width, place.size.height]);
  }
  for (UIView *child in view.subviews) [self look:child depth:depth + 1 opacity:opacity];
}

- (void)refresh:(CADisplayLink *)link {
  double gap = link.timestamp - self.lastRefresh;
  self.lastRefresh = link.timestamp;
  if (!self.known) { self.known = [NSHashTable weakObjectsHashTable]; [self learn:self.window]; }
  [self attachRows];
  if (self.list && self.list.contentOffset.y != self.listOffset) {
    self.listOffset = self.list.contentOffset.y;
    say([NSString stringWithFormat:@"list offset=%.2f", self.listOffset]);
  }
  if (CACurrentMediaTime() > self.watchUntil) return;
  if (gap > link.duration * 1.5) say([NSString stringWithFormat:@"missed %.0f refreshes gap_ms=%.2f", gap / link.duration - 1, gap * 1000]);
  if (!self.listsViews) return;
  for (UIWindow *window in self.window.windowScene.windows) [self look:window depth:0 opacity:1];
}

- (UIContextMenuConfiguration *)contextMenuInteraction:(UIContextMenuInteraction *)interaction configurationForMenuAtLocation:(CGPoint)location {
  [self watch];
  CGPoint at = [self.list convertPoint:location toView:nil];
  say([NSString stringWithFormat:@"row menu asked for at %.0f,%.0f", at.x, at.y]);
  if (at.y < 140) return nil;
  [self.anchor removeFromSuperview];
  self.anchor = [[UIView alloc] initWithFrame:CGRectMake(location.x - 1, location.y - 1, 2, 2)];
  [self.list addSubview:self.anchor];
  return [UIContextMenuConfiguration configurationWithIdentifier:nil previewProvider:nil actionProvider:^(NSArray *suggested) { return [self menu]; }];
}
- (UITargetedPreview *)clearPreview {
  UIPreviewParameters *parameters = [[UIPreviewParameters alloc] init];
  parameters.backgroundColor = UIColor.clearColor;
  parameters.shadowPath = [UIBezierPath bezierPath];
  return [[UITargetedPreview alloc] initWithView:self.anchor parameters:parameters];
}
- (UITargetedPreview *)contextMenuInteraction:(UIContextMenuInteraction *)interaction configuration:(UIContextMenuConfiguration *)configuration highlightPreviewForItemWithIdentifier:(id<NSCopying>)identifier {
  return self.anchor.window ? [self clearPreview] : nil;
}
- (UITargetedPreview *)contextMenuInteraction:(UIContextMenuInteraction *)interaction configuration:(UIContextMenuConfiguration *)configuration dismissalPreviewForItemWithIdentifier:(id<NSCopying>)identifier {
  return self.anchor.window ? [self clearPreview] : nil;
}
- (void)contextMenuInteraction:(UIContextMenuInteraction *)interaction willDisplayMenuForConfiguration:(UIContextMenuConfiguration *)configuration animator:(id<UIContextMenuInteractionAnimating>)animator {
  say(@"menu will display");
  probe.awaitsRefresh = YES;
  [animator addCompletion:^{ say(@"menu display animation complete"); }];
}
- (void)contextMenuInteraction:(UIContextMenuInteraction *)interaction willEndForConfiguration:(UIContextMenuConfiguration *)configuration animator:(id<UIContextMenuInteractionAnimating>)animator {
  say(@"menu will end");
  [animator addCompletion:^{ say(@"menu end animation complete"); }];
}
@end

__attribute__((constructor)) static void load(void) {
  probe = [Probe new];
  probe.listsViews = getenv("MENU_VIEWS") != NULL;
  probe.from = setting("MENU_FROM", @"kit");
  probe.onDown = [setting("MENU_ON", @"up") isEqual:@"down"];
  NSArray<NSString *> *sides = [setting("MENU_BUTTON", @"346,74,44,44") componentsSeparatedByString:@","];
  probe.place = CGRectMake(sides[0].doubleValue, sides[1].doubleValue, sides[2].doubleValue, sides[3].doubleValue);
  dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{ [probe start]; });
}
