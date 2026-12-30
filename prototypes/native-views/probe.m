// PROTOTYPE, not to merge (#1160). Injected into the scenarios app in the simulator.
// CONTEST: off | on (scrollers' pans and the sheet's drag wait for it) | all (every recognizer of the platform's waits)
// RULES:   app (the host's own shouldBegin rules stay) | contest (the sheet's and its scrollers' own rules are taken out)
// CLAIM:   the distance at which the contest decides, 8 unless given
// CONTROL: in (the native control inside the scroller) | over (beside it, over the scroller) | none
#import <UIKit/UIKit.h>
#import <UIKit/UIGestureRecognizerSubclass.h>
#import <Metal/Metal.h>
#import <QuartzCore/QuartzCore.h>
#import <objc/runtime.h>
#import <notify.h>
#import <mach/mach.h>

static NSString *setting(const char *name, NSString *otherwise) { const char *v = getenv(name); return v ? @(v) : otherwise; }
static void say(NSString *line) { fprintf(stderr, "probe %.2f %s\n", CACurrentMediaTime() * 1000, line.UTF8String); }
static NSArray<NSNumber *> *numbers(NSString *list) {
  NSMutableArray *all = [NSMutableArray new];
  for (NSString *one in [list componentsSeparatedByString:@","]) [all addObject:@(one.doubleValue)];
  return all;
}
static CGPoint downAt; static NSTimeInterval downTime; static BOOL fingerDown;
static double travelNow;
static UIWindow *mainWindow;

static NSString *shortName(UIGestureRecognizer *r) {
  return [NSString stringWithFormat:@"%@%@ on %@", r.class, r.name ? [@":" stringByAppendingString:r.name] : @"", r.view.class];
}

@interface Contest : UIGestureRecognizer <UIGestureRecognizerDelegate>
@property CGPoint start; @property double claim; @property BOOL waitsAll; @property BOOL wantsSideways; @property CGRect slider; @property (weak) UIView *sheet;
@end
@implementation Contest
- (BOOL)somethingOfOursWants:(UITouch *)touch {
  if (!self.sheet) { for (UIView *v = touch.view; v; v = v.superview) if ([NSStringFromClass(v.class) isEqual:@"HostSheetView"]) return NO; return YES; }                                   // the panes' sideways drag lies under the whole window
  UIView *hit = touch.view;
  for (UIView *v = hit; v; v = v.superview) if ([v isKindOfClass:UIControl.class]) return NO;
  return CGRectContainsPoint(self.slider, [touch locationInView:nil]);
}
- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
  self.start = [touches.anyObject locationInView:nil];
  if (![self somethingOfOursWants:touches.anyObject]) { say(@"contest: nothing of ours, fails on the way down"); self.state = UIGestureRecognizerStateFailed; }
}
- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
  CGPoint p = [touches.anyObject locationInView:nil];
  double x = p.x - self.start.x, y = p.y - self.start.y;
  if (self.state == UIGestureRecognizerStateBegan || self.state == UIGestureRecognizerStateChanged) { self.state = UIGestureRecognizerStateChanged; return; }
  if (self.state != UIGestureRecognizerStatePossible || hypot(x, y) < self.claim) return;
  BOOL sideways = fabs(x) > fabs(y);
  say([NSString stringWithFormat:@"contest: %@ at travel %.1f", sideways ? @"claims" : @"not mine", hypot(x, y)]);
  self.state = sideways ? UIGestureRecognizerStateBegan : UIGestureRecognizerStateFailed;
}
- (void)touchesEnded:(NSSet<UITouch *> *)t withEvent:(UIEvent *)e { self.state = self.state == UIGestureRecognizerStatePossible ? UIGestureRecognizerStateFailed : UIGestureRecognizerStateEnded; }
- (void)touchesCancelled:(NSSet<UITouch *> *)t withEvent:(UIEvent *)e { say(@"contest: touches cancelled"); self.state = self.state == UIGestureRecognizerStatePossible ? UIGestureRecognizerStateFailed : UIGestureRecognizerStateCancelled; }
- (BOOL)canBePreventedByGestureRecognizer:(UIGestureRecognizer *)other { say([NSString stringWithFormat:@"contest: prevented by %@", shortName(other)]); return YES; }
- (BOOL)canPreventGestureRecognizer:(UIGestureRecognizer *)other { return YES; }
- (BOOL)gestureRecognizer:(UIGestureRecognizer *)g shouldBeRequiredToFailByGestureRecognizer:(UIGestureRecognizer *)other {
  if (self.waitsAll) return YES;
  if (![other isKindOfClass:UIPanGestureRecognizer.class]) return NO;
  if ([other.view isKindOfClass:UIScrollView.class]) return other == ((UIScrollView *)other.view).panGestureRecognizer;
  return [NSStringFromClass(other.view.class) hasPrefix:@"UIDropShadow"] || [NSStringFromClass(other.view.class) hasPrefix:@"_UISheet"] || [NSStringFromClass(other.view.class) containsString:@"Transition"];
}
@end

// FIX: a segmented control that lets a pan up or down take the finger from it.
@interface LettingControl : UISegmentedControl @end
@implementation LettingControl
- (BOOL)gestureRecognizerShouldBegin:(UIGestureRecognizer *)r {
  BOOL own = [super gestureRecognizerShouldBegin:r], lets = own;
  if ([r.view isKindOfClass:UIScrollView.class] && [r isKindOfClass:UIPanGestureRecognizer.class]) { CGPoint t = [(UIPanGestureRecognizer *)r translationInView:self]; if (fabs(t.y) > fabs(t.x)) lets = YES; }
  say([NSString stringWithFormat:@"control asked: %@ may begin: itself %d, letting %d", shortName(r), own, lets]);
  return lets;
}
@end

@interface Probe : NSObject
@property NSHashTable *known; @property UISegmentedControl *control; @property (weak) UIView *sheet; @property (weak) UIScrollView *scroller;
@property NSMapTable *offsets; @property CGRect sheetPlace; @property CADisplayLink *link; @property NSTimeInterval last; @property NSMutableArray *keep;
@end
static Probe *probe;

static void take_out_rules(const char *name) {
  Class c = objc_getClass(name); SEL s = @selector(gestureRecognizerShouldBegin:);
  Method m = class_getInstanceMethod(c, s); IMP above = class_getMethodImplementation(class_getSuperclass(c), s);
  if (m && above) { method_setImplementation(m, above); say([NSString stringWithFormat:@"rules of %s taken out", name]); }
}

@implementation Probe
- (void)saw:(UIGestureRecognizer *)r {
  static const char *names[] = {"possible", "began", "changed", "ended", "cancelled", "failed"};
  if (r.state == UIGestureRecognizerStateChanged) return;
  say([NSString stringWithFormat:@"%s %@ travel=%.1f after_down_ms=%.1f", names[r.state], shortName(r), travelNow, (CACurrentMediaTime() - downTime) * 1000]);
}
- (void)learn:(UIView *)view {
  for (UIGestureRecognizer *r in view.gestureRecognizers) if (![self.known containsObject:r]) { [self.known addObject:r]; [r addTarget:self action:@selector(saw:)]; }
  if ([view isKindOfClass:UIScrollView.class] && ![self.offsets objectForKey:view]) [self.offsets setObject:@(((UIScrollView *)view).contentOffset.y) forKey:view];
  if (!self.sheet && [NSStringFromClass(view.class) isEqual:@"HostSheetView"]) { self.sheet = view; dispatch_after(dispatch_time(0, 700 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{ [self furnish:view]; }); }
  for (UIView *child in view.subviews) [self learn:child];
}
- (Contest *)contestOn:(UIView *)view {
  NSString *how = setting("CONTEST", @"off");
  if ([how isEqual:@"off"]) return nil;
  Contest *c = [[Contest alloc] initWithTarget:nil action:nil];
  c.claim = setting("CLAIM", @"8").doubleValue; c.waitsAll = [how isEqual:@"all"]; c.delegate = c;
  c.cancelsTouchesInView = NO; c.delaysTouchesBegan = NO; c.delaysTouchesEnded = NO;
  [view addGestureRecognizer:c];
  return c;
}
- (void)furnish:(UIView *)sheet {
  NSString *where = setting("CONTROL", @"in");
  UIScrollView *scroller = nil;
  for (UIView *v in sheet.subviews) if ([NSStringFromClass(v.class) isEqual:@"HostChildScrollView"]) { UIScrollView *s = (id)v; if (s.contentSize.height > s.bounds.size.height) scroller = s; }
  self.scroller = scroller;
  say([NSString stringWithFormat:@"sheet %@ scroller %@ content %@", NSStringFromCGRect([sheet convertRect:sheet.bounds toView:nil]), NSStringFromCGRect([scroller convertRect:scroller.bounds toView:nil]), NSStringFromCGSize(scroller.contentSize)]);
  if (![where isEqual:@"none"] && scroller) {
    Class kind = getenv("FIX") ? LettingControl.class : UISegmentedControl.class;
    UISegmentedControl *c = [[kind alloc] initWithItems:@[@"Light", @"Dark", @"System"]];
    c.selectedSegmentIndex = 0;
    NSArray *p = numbers(setting("CONTROL_AT", @"160,20,210,32"));
    c.frame = CGRectMake([p[0] doubleValue], [p[1] doubleValue], [p[2] doubleValue], [p[3] doubleValue]);
    [c addTarget:self action:@selector(chose:) forControlEvents:UIControlEventValueChanged];
    [c addTarget:self action:@selector(lost:) forControlEvents:UIControlEventTouchCancel];
    say([NSString stringWithFormat:@"natural size %@", NSStringFromCGSize([c sizeThatFits:CGSizeZero])]);
    [([where isEqual:@"in"] ? scroller : sheet) addSubview:c];
    self.control = c;
    say([NSString stringWithFormat:@"control at %@", NSStringFromCGRect([c convertRect:c.bounds toView:nil])]);
    for (UIView *v = c; v; v = v.superview) for (UIGestureRecognizer *r in v.gestureRecognizers) say([NSString stringWithFormat:@"has %@", shortName(r)]);
  }
  Contest *c = [self contestOn:sheet];
  c.sheet = sheet;
  NSArray *s = numbers(setting("SLIDER", @"0,0,0,0"));
  c.slider = CGRectMake([s[0] doubleValue], [s[1] doubleValue], [s[2] doubleValue], [s[3] doubleValue]);
}
- (void)chose:(UISegmentedControl *)c { say([NSString stringWithFormat:@"control chose %ld travel=%.1f", (long)c.selectedSegmentIndex, travelNow]); }
- (void)lost:(UISegmentedControl *)c { say([NSString stringWithFormat:@"control touch cancelled travel=%.1f", travelNow]); }
- (void)refresh:(CADisplayLink *)link {
  double gap = link.timestamp - self.last; self.last = link.timestamp;
  if (gap > link.duration * 1.5 && gap < 5) say([NSString stringWithFormat:@"missed %.0f", gap / link.duration - 1]);
  if (!fingerDown || CACurrentMediaTime() - downTime < 0.03) for (UIWindow *w in mainWindow.windowScene.windows) [self learn:w];
  for (UIScrollView *s in self.offsets.keyEnumerator.allObjects) {
    double was = [[self.offsets objectForKey:s] doubleValue];
    if (s.contentOffset.y != was) { say([NSString stringWithFormat:@"offset %@ %.2f from %.2f after_down_ms=%.1f travel=%.1f", s.class, s.contentOffset.y, was, (CACurrentMediaTime() - downTime) * 1000, travelNow]); [self.offsets setObject:@(s.contentOffset.y) forKey:s]; }
  }
  UIView *sheet = self.sheet;
  if (sheet.window) {
    CALayer *shown = sheet.layer.presentationLayer ?: sheet.layer;
    CGRect place = [shown convertRect:shown.bounds toLayer:sheet.window.layer.presentationLayer];
    if (fabs(place.origin.y - self.sheetPlace.origin.y) > 0.5) { self.sheetPlace = place; say([NSString stringWithFormat:@"sheet top %.1f", place.origin.y]); }
  } else if (self.sheetPlace.size.height > 0) { self.sheetPlace = CGRectZero; say(@"sheet gone"); }
}
@end

static void (*oldSend)(id, SEL, UIEvent *);
static void send(UIWindow *self, SEL _cmd, UIEvent *event) {
  UITouch *t = event.type == UIEventTypeTouches ? event.allTouches.anyObject : nil;
  if (t) {
    CGPoint p = [t locationInView:nil];
    if (t.phase == UITouchPhaseBegan) { downAt = p; downTime = CACurrentMediaTime(); fingerDown = YES; travelNow = 0; say([NSString stringWithFormat:@"down %.0f,%.0f on %@", p.x, p.y, t.view.class]); }
    travelNow = hypot(p.x - downAt.x, p.y - downAt.y);
    if (t.phase == UITouchPhaseMoved && getenv("MOVES")) say([NSString stringWithFormat:@"move %.1f,%.1f travel=%.1f", p.x, p.y, travelNow]);
    if (t.phase == UITouchPhaseEnded || t.phase == UITouchPhaseCancelled) { fingerDown = NO; say([NSString stringWithFormat:@"%s travel=%.1f", t.phase == UITouchPhaseEnded ? "lift" : "taken", travelNow]); }
  }
  oldSend(self, _cmd, event);
}

#pragma mark surfaces

static id<MTLDevice> device; static id<MTLCommandQueue> queue; static id<MTLRenderPipelineState> pipeline;
typedef struct { float width, height, inset, border, alpha, r, g, b; } Look;
static void ready_metal(void) {
  if (device) return;
  device = MTLCreateSystemDefaultDevice(); queue = [device newCommandQueue];
  NSString *source = @"#include <metal_stdlib>\nusing namespace metal;\nstruct Look{float width,height,inset,border,alpha,r,g,b;};\n"
    "vertex float4 v(uint i [[vertex_id]]){float2 p[3]={float2(-1,-1),float2(3,-1),float2(-1,3)};return float4(p[i],0,1);}\n"
    "fragment float4 f(float4 at [[position]],constant Look&l [[buffer(0)]]){if(at.x<l.inset||at.y<l.inset||at.x>l.inset+l.width||at.y>l.inset+l.height)return float4(0);"
    "float2 q=float2(at.x-l.inset,at.y-l.inset);bool edge=q.x<l.border||q.y<l.border||q.x>l.width-l.border||q.y>l.height-l.border;float3 c=edge?float3(1,1,1):float3(l.r,l.g,l.b);return float4(c*l.alpha,l.alpha);}";
  NSError *error = nil; id<MTLLibrary> library = [device newLibraryWithSource:source options:nil error:&error];
  if (!library) { say(error.description); return; }
  MTLRenderPipelineDescriptor *d = [MTLRenderPipelineDescriptor new];
  d.vertexFunction = [library newFunctionWithName:@"v"]; d.fragmentFunction = [library newFunctionWithName:@"f"]; d.colorAttachments[0].pixelFormat = MTLPixelFormatBGRA8Unorm;
  pipeline = [device newRenderPipelineStateWithDescriptor:d error:&error];
}
static CAMetalLayer *surface(void) {
  CAMetalLayer *l = [CAMetalLayer layer]; l.device = device; l.pixelFormat = MTLPixelFormatBGRA8Unorm; l.framebufferOnly = NO; l.opaque = NO;
  l.contentsScale = UIScreen.mainScreen.scale; l.contentsGravity = kCAGravityTopLeft; l.presentsWithTransaction = YES; l.actions = @{@"bounds": NSNull.null, @"position": NSNull.null, @"contents": NSNull.null};
  return l;
}
static double paint(CAMetalLayer *l, Look look) {
  double t = CACurrentMediaTime(); id<CAMetalDrawable> drawable = [l nextDrawable]; double waited = (CACurrentMediaTime() - t) * 1000;
  if (!drawable) { say(@"no drawable"); return waited; }
  id<MTLCommandBuffer> buffer = [queue commandBuffer]; MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor new];
  pass.colorAttachments[0].texture = drawable.texture; pass.colorAttachments[0].loadAction = MTLLoadActionClear; pass.colorAttachments[0].storeAction = MTLStoreActionStore;
  id<MTLRenderCommandEncoder> e = [buffer renderCommandEncoderWithDescriptor:pass];
  [e setRenderPipelineState:pipeline]; [e setFragmentBytes:&look length:sizeof look atIndex:0]; [e drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3]; [e endEncoding];
  [buffer commit]; [buffer waitUntilScheduled]; [drawable present];
  return waited;
}
static double memory(void) {
  task_vm_info_data_t info; mach_msg_type_number_t count = TASK_VM_INFO_COUNT; task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&info, &count);
  return info.phys_footprint / 1048576.0;
}

// A stand-in for a native view (a red box of UIKit's) and a surface over it (green, with a white edge) whose sizes change together.
@interface Moving : NSObject
@property UIView *paper, *native; @property UISegmentedControl *control; @property CALayer *clip; @property NSMutableArray<CAMetalLayer *> *surfaces; @property NSString *kind; @property int refreshes, missed, count, resizes; @property double worst, total, last, startMemory, peakMemory, slowest; @property CADisplayLink *link; @property CGSize was;
@end
@implementation Moving
- (void)startAs:(NSString *)kind count:(int)count {
  ready_metal(); self.kind = kind; self.count = count; self.surfaces = [NSMutableArray new];
  self.startMemory = memory(); self.peakMemory = self.startMemory;
  self.paper = [[UIView alloc] initWithFrame:mainWindow.bounds]; self.paper.backgroundColor = UIColor.blackColor; [mainWindow addSubview:self.paper];
  if ([kind isEqual:@"control"]) {
    for (int i = 0; i < 1; i++) { CAMetalLayer *l = surface(); [self.surfaces addObject:l]; [self.paper.layer addSublayer:l]; }
    self.control = [[UISegmentedControl alloc] initWithItems:@[@"One", @"Two", @"Three"]]; self.control.selectedSegmentIndex = 0; self.control.backgroundColor = UIColor.redColor;
    self.control.bounds = CGRectMake(0, 0, 240, 32); self.control.center = CGPointMake(201, 400); [self.paper addSubview:self.control];
  } else {
    if (![kind isEqual:@"many"]) { self.native = [UIView new]; self.native.backgroundColor = UIColor.redColor; [self.paper addSubview:self.native]; }
    self.clip = [CALayer layer]; self.clip.masksToBounds = YES; self.clip.actions = @{@"bounds": NSNull.null, @"position": NSNull.null}; [self.paper.layer addSublayer:self.clip];
    for (int i = 0; i < count; i++) { CAMetalLayer *l = surface(); [self.surfaces addObject:l]; [([kind isEqual:@"full"] ? self.clip : self.paper.layer) addSublayer:l]; }
  }
  self.link = [CADisplayLink displayLinkWithTarget:self selector:@selector(step:)]; [self.link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
}
- (void)size:(CAMetalLayer *)l to:(CGSize)size {
  CGSize pixels = CGSizeMake(round(size.width * l.contentsScale), round(size.height * l.contentsScale));
  if (!CGSizeEqualToSize(l.drawableSize, pixels)) { l.drawableSize = pixels; self.resizes++; }
}
- (void)step:(CADisplayLink *)link {
  if (self.last > 0 && link.timestamp - self.last > link.duration * 1.5) self.missed += (int)round((link.timestamp - self.last) / link.duration) - 1;
  self.last = link.timestamp; double began = CACurrentMediaTime(), waited = 0; float scale = UIScreen.mainScreen.scale;
  double phase = self.refreshes / 40.0, share = 0.5 - 0.5 * cos(phase * M_PI);
  [CATransaction begin]; [CATransaction setDisableActions:YES];
  if ([self.kind isEqual:@"control"]) {
    double zoom = 0.6 + 0.4 * share, alpha = 0.2 + 0.8 * share; CGSize whole = CGSizeMake(300, 80), shown = CGSizeMake(300 * zoom, 80 * zoom); CAMetalLayer *l = self.surfaces[0];
    l.frame = CGRectMake(201 - whole.width / 2, 400 - whole.height / 2, whole.width, whole.height); [self size:l to:whole];
    self.control.transform = CGAffineTransformMakeScale(zoom, zoom); self.control.alpha = alpha;
    Look look = {shown.width * scale, shown.height * scale, 0, 0, alpha, 0, 1, 0}; l.frame = CGRectMake(201 - shown.width / 2, 400 - shown.height / 2, whole.width, whole.height); waited += paint(l, look);
  } else if ([self.kind isEqual:@"many"]) {
    for (int i = 0; i < self.count; i++) { CAMetalLayer *l = self.surfaces[i]; l.frame = CGRectMake(20 + 40 * share, 60 + i * 50, 340, 44); [self size:l to:l.frame.size]; Look look = {340 * scale, 44 * scale, 0, 6, 0.8, 0, 1, 0}; waited += paint(l, look); }
  } else {
    CGRect r = CGRectMake(40, 200, 120 + 200 * share, 60 + 300 * share); r.size.width = round(r.size.width * scale) / scale; r.size.height = round(r.size.height * scale) / scale;
    self.native.frame = CGRectInset(r, -10, -10); CAMetalLayer *l = self.surfaces[0]; CGSize size = r.size; Look look = {r.size.width * scale, r.size.height * scale, 0, 6, 1, 0, 1, 0};
    if ([self.kind isEqual:@"rounded"]) size = CGSizeMake(ceil(r.size.width / 64) * 64, ceil(r.size.height / 64) * 64);
    if ([self.kind isEqual:@"full"]) { size = mainWindow.bounds.size; self.clip.frame = r; l.frame = CGRectMake(0, 0, size.width, size.height); } else l.frame = (CGRect){r.origin, size};
    [self size:l to:size]; waited += paint(l, look);
  }
  [CATransaction commit];
  double took = (CACurrentMediaTime() - began) * 1000; self.total += took; self.worst = MAX(self.worst, waited); self.slowest = MAX(self.slowest, took); self.peakMemory = MAX(self.peakMemory, memory());
  if (++self.refreshes == 240) {
    [self.link invalidate]; [self.paper removeFromSuperview];
    say([NSString stringWithFormat:@"surfaces %@ count=%d refreshes=%d missed=%d mean_ms=%.2f slowest_ms=%.2f worst_wait_for_drawable_ms=%.2f resizes=%d memory_mb_before=%.1f peak=%.1f metal_mb=%.1f", self.kind, self.count, self.refreshes, self.missed, self.total / self.refreshes, self.slowest, self.worst, self.resizes, self.startMemory, self.peakMemory, device.currentAllocatedSize / 1048576.0]);
  }
}
@end

// A bare double tap and a bare scroll view over everything, to measure UIKit's own distances.
@interface Bare : NSObject @end
@implementation Bare
- (void)tapped:(UITapGestureRecognizer *)r { say([NSString stringWithFormat:@"bare tap of %lu travel=%.1f", (unsigned long)r.numberOfTapsRequired, travelNow]); }
@end

static NSMutableArray *kept;
static void on(const char *name, void (^work)(void)) { int token; notify_register_dispatch(name, &token, dispatch_get_main_queue(), ^(int t) { work(); }); }

__attribute__((constructor)) static void load(void) {
  kept = [NSMutableArray new];
  dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
    for (UIScene *s in UIApplication.sharedApplication.connectedScenes) if ([s isKindOfClass:UIWindowScene.class]) for (UIWindow *w in ((UIWindowScene *)s).windows) if (!mainWindow) mainWindow = w;
    Method m = class_getInstanceMethod(UIWindow.class, @selector(sendEvent:)); oldSend = (void *)method_getImplementation(m); method_setImplementation(m, (IMP)send);
    if ([setting("RULES", @"app") isEqual:@"contest"]) { take_out_rules("HostSheetView"); take_out_rules("HostChildScrollView"); }
    probe = [Probe new]; probe.known = [NSHashTable weakObjectsHashTable]; probe.offsets = [NSMapTable weakToStrongObjectsMapTable];
    [probe learn:mainWindow]; [probe contestOn:mainWindow];
    probe.link = [CADisplayLink displayLinkWithTarget:probe selector:@selector(refresh:)]; [probe.link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
    say(@"ready");
    for (NSString *kind in @[@"exact", @"rounded", @"full", @"control"]) on([@"probe." stringByAppendingString:kind].UTF8String, ^{ Moving *m = [Moving new]; [kept addObject:m]; [m startAs:kind count:1]; });
    for (int n = 1; n <= 16; n++) on([NSString stringWithFormat:@"probe.many%d", n].UTF8String, ^{ Moving *m = [Moving new]; [kept addObject:m]; [m startAs:@"many" count:n]; });
    on("probe.bare", ^{
      UIScrollView *s = [[UIScrollView alloc] initWithFrame:mainWindow.bounds]; s.backgroundColor = UIColor.grayColor; s.contentSize = CGSizeMake(402, 4000); [mainWindow addSubview:s];
      Bare *b = [Bare new]; [kept addObject:b];
      for (int n = 1; n <= 2; n++) { UITapGestureRecognizer *t = [[UITapGestureRecognizer alloc] initWithTarget:b action:@selector(tapped:)]; t.numberOfTapsRequired = n; [s addGestureRecognizer:t]; }
      UIPanGestureRecognizer *p = [UIPanGestureRecognizer new]; UIView *v = [[UIView alloc] initWithFrame:CGRectMake(0, 600, 402, 200)]; v.backgroundColor = UIColor.brownColor; [v addGestureRecognizer:p]; [s addSubview:v];
      [probe learn:s]; say(@"bare ready");
    });
  });
}
