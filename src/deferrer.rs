use crate::queue::FnOnceQueue;
use crate::{Core, Stakker};
use std::marker::PhantomData;
use std::ptr;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;

static ONCE: AtomicBool = AtomicBool::new(false);

// Use *const to make it !Send and !Sync
pub struct Deferrer<A>(PhantomData<*const A>);

impl<A> Clone for Deferrer<A> {
	fn clone(&self) -> Self {
		*self
	}
}

impl<A> Copy for Deferrer<A> {}

impl<A: 'static> Deferrer<A> {
	fn queue() -> *mut FnOnceQueue<Stakker<A>> {
		static mut QUEUE: FnOnceQueue<()> = FnOnceQueue::new();
		&raw mut QUEUE as _
	}

    pub(crate) fn new() -> Self {
		ONCE.compare_exchange(false, true, Relaxed, Relaxed).expect("Stakker instance already acquired.");

        Self(PhantomData)
    }

    pub(crate) fn swap_queue(&self, queue: &mut FnOnceQueue<Stakker<A>>) {
        // Safety: The running thread has exclusive access to QUEUE;
        // see above.  The operation doesn't call into any method
        // which might also attempt to access the same global.
        // This code cannot be called before QUEUE is initialised.
        unsafe {
        	ptr::swap(queue, Self::queue());
        }
    }

    // Set the queue and discard the old value
    #[inline]
    pub(crate) fn set_queue(&self, mut queue: FnOnceQueue<Stakker<A>>) {
        self.swap_queue(&mut queue);
    }

    #[inline]
    pub fn defer(&self, f: impl FnOnce(&mut A, &mut Core<A>) + 'static) {
        // Safety: The running thread has exclusive access to QUEUE;
        // see above.  The operation doesn't call into any method
        // which might also attempt to access the same global.
        // This code cannot be called before QUEUE is initialised.
        unsafe {
            (*Self::queue()).push(|s| f(&mut s.app, &mut s.core));
        };
    }
}
