use crate::queue::FnOnceQueue;
use crate::Stakker;
use std::marker::PhantomData;
use std::mem;
use std::mem::MaybeUninit;
use std::sync::Once;
use std::thread::ThreadId;

// ONCE protects initialisation of LOCKED_TO_THREAD and QUEUE
static ONCE: Once = Once::new();

// Thread onto which this QUEUE is locked.  Once initialised it
// remains constant.
static mut LOCKED_TO_THREAD: Option<ThreadId> = None;

// QUEUE is only ever accessed by the thread registered in
// LOCKED_TO_THREAD, which is guaranteed by the checks below.
//
// Due to problems making FnOnceQueue::new() const in queue/boxed.rs
// (due to compiler complaining about `&mut` in the type created by
// Vec::new()), we can't initialise this here.  MaybeUninit is used
// because all the code that accesses it can only run after
// LOCKED_TO_THREAD and QUEUE are initialised, so at that point we can
// assume that it is initialised without doing any checks, for
// efficiency.
static mut QUEUE: MaybeUninit<FnOnceQueue<Stakker>> = MaybeUninit::uninit();

// Use *const to make it !Send and !Sync
#[derive(Clone)]
pub struct Deferrer(PhantomData<*const u8>);

impl Deferrer {
    pub(crate) fn new() -> Self {
        // Safety: Once LOCKED_TO_THREAD is set to a ThreadId, QUEUE
        // and TASK will only be accessed from that thread.  This is
        // guaranteed by this check and the fact that DeferrerAux is
        // !Send and !Sync.  So there are no data races on QUEUE or
        // TASK.  QUEUE is initialised only once, and this constructor
        // guarantees that it is initialised before use.
        let tid = std::thread::current().id();
        unsafe {
            ONCE.call_once(|| {
                LOCKED_TO_THREAD = Some(tid);
                QUEUE.write(FnOnceQueue::new());
            });
            assert_eq!(
                LOCKED_TO_THREAD,
                Some(tid),
                "Attempted to create another Stakker instance on a different thread.  {}",
                "Enable crate feature `multi-thread` to allow this."
            );
        }
        Self(PhantomData)
    }

    pub(crate) fn swap_queue(&self, queue: &mut FnOnceQueue<Stakker>) {
        // Safety: The running thread has exclusive access to QUEUE;
        // see above.  The operation doesn't call into any method
        // which might also attempt to access the same global.
        // This code cannot be called before QUEUE is initialised.
        unsafe {
            mem::swap(queue, QUEUE.assume_init_mut());
        }
    }

    // Set the queue and discard the old value
    #[inline]
    pub(crate) fn set_queue(&self, mut queue: FnOnceQueue<Stakker>) {
        self.swap_queue(&mut queue);
    }

    #[inline]
    pub fn defer(&self, f: impl FnOnce(&mut Stakker) + 'static) {
        // Safety: The running thread has exclusive access to QUEUE;
        // see above.  The operation doesn't call into any method
        // which might also attempt to access the same global.
        // This code cannot be called before QUEUE is initialised.
        unsafe {
            QUEUE.assume_init_mut().push(f);
        };
    }
}
