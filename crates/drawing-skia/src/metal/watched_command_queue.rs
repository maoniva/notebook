use std::ptr::NonNull;
use std::sync::{Arc, OnceLock};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject, Sel};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_metal::{
    MTLCommandBuffer, MTLCommandBufferDescriptor, MTLCommandBufferStatus, MTLCommandQueue,
};

type CommandBuffer = Retained<ProtocolObject<dyn MTLCommandBuffer>>;
type CommandQueue = Retained<ProtocolObject<dyn MTLCommandQueue>>;

/// Is told of every command buffer made on a renderer's command queue, Skia's among them, and how it ended.
pub trait CommandWatcher: Send + Sync {
    /// A command buffer is being made. The number given is handed back when it ends.
    fn commands_made(&self) -> u64;
    /// The graphics card completed the command buffer made under `number`, or `failed` it. One made before the watcher
    /// was given has no number: Skia makes the one its first frame is drawn with as soon as it is made ready. Called
    /// on a thread of Metal's.
    fn commands_ended(&self, number: Option<u64>, failed: bool);
}

pub struct WatchedCommandQueueIvars {
    queue: CommandQueue,
    watcher: Arc<OnceLock<Arc<dyn CommandWatcher>>>,
}

define_class!(
    // SAFETY: NSObject has no requirements on its subclasses, and the class implements no `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "WatchedCommandQueue"]
    #[ivars = WatchedCommandQueueIvars]
    pub struct WatchedCommandQueue;

    impl WatchedCommandQueue {
        #[unsafe(method_id(commandBuffer))]
        fn command_buffer(&self) -> Option<CommandBuffer> {
            self.watched(self.ivars().queue.commandBuffer())
        }

        #[unsafe(method_id(commandBufferWithDescriptor:))]
        fn command_buffer_with_descriptor(
            &self,
            descriptor: &MTLCommandBufferDescriptor,
        ) -> Option<CommandBuffer> {
            self.watched(self.ivars().queue.commandBufferWithDescriptor(descriptor))
        }

        #[unsafe(method_id(commandBufferWithUnretainedReferences))]
        fn command_buffer_with_unretained_references(&self) -> Option<CommandBuffer> {
            self.watched(self.ivars().queue.commandBufferWithUnretainedReferences())
        }

        #[unsafe(method(forwardingTargetForSelector:))]
        fn forwarding_target(&self, _selector: Sel) -> *const AnyObject {
            Retained::as_ptr(&self.ivars().queue).cast()
        }

        #[unsafe(method(respondsToSelector:))]
        fn responds_to_selector(&self, selector: Sel) -> bool {
            // SAFETY: `respondsToSelector:` takes a selector and gives a boolean, on NSObject as here.
            let itself: bool = unsafe { msg_send![super(self), respondsToSelector: selector] };
            // SAFETY: as above, on the queue, which is an NSObject too.
            itself || unsafe { msg_send![&*self.ivars().queue, respondsToSelector: selector] }
        }
    }
);

// SAFETY: Metal's command queue may be used from any thread, the watcher is `Send` and `Sync`, and the class holds
// nothing else.
unsafe impl Send for WatchedCommandQueue {}
// SAFETY: as above.
unsafe impl Sync for WatchedCommandQueue {}

impl WatchedCommandQueue {
    pub fn new(queue: CommandQueue) -> Retained<Self> {
        let this = Self::alloc().set_ivars(WatchedCommandQueueIvars {
            queue,
            watcher: Arc::default(),
        });
        // SAFETY: `init` is NSObject's designated initialiser.
        unsafe { msg_send![super(this), init] }
    }

    /// Tells `watcher` of every command buffer made from now on, and of the end of those made before. Only the first
    /// watcher given is told.
    pub fn watch(&self, watcher: Arc<dyn CommandWatcher>) {
        let _ = self.ivars().watcher.set(watcher);
    }

    /// The queue as Metal's protocol has it, for Skia and for whoever presents.
    pub fn as_command_queue(&self) -> &ProtocolObject<dyn MTLCommandQueue> {
        let this: *const Self = self;
        // SAFETY: a `ProtocolObject` is any object that answers the protocol's messages, laid out as the object
        // itself. This one answers those that make a command buffer, NSObject those of its own protocol, and every
        // other message is forwarded to a real command queue. It may be used from any thread as the protocol asks:
        // what it holds is `Send` and `Sync`.
        unsafe { &*this.cast::<ProtocolObject<dyn MTLCommandQueue>>() }
    }

    fn watched(&self, command_buffer: Option<CommandBuffer>) -> Option<CommandBuffer> {
        let command_buffer = command_buffer?;
        tell_of_its_end(&command_buffer, Arc::clone(&self.ivars().watcher));
        Some(command_buffer)
    }
}

fn tell_of_its_end(
    command_buffer: &CommandBuffer,
    watcher: Arc<OnceLock<Arc<dyn CommandWatcher>>>,
) {
    let number = watcher.get().map(|watcher| watcher.commands_made());
    let ended = RcBlock::new(
        move |command_buffer: NonNull<ProtocolObject<dyn MTLCommandBuffer>>| {
            // SAFETY: Metal calls the handler with the command buffer that ended, which lives through the call.
            let status = unsafe { command_buffer.as_ref() }.status();
            if let Some(watcher) = watcher.get() {
                watcher.commands_ended(number, status == MTLCommandBufferStatus::Error);
            }
        },
    );
    // SAFETY: the pointer is to a live block of the handler's type, which Metal copies. The handler runs on a thread
    // of Metal's, and holds only a number and the place of a watcher that is `Send` and `Sync`.
    unsafe { command_buffer.addCompletedHandler(RcBlock::as_ptr(&ended)) };
}
