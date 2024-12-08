use crate::queue::FnOnceQueue;
use crate::Stakker;
use std::cell::{Cell, UnsafeCell};
use std::mem;
use std::rc::Rc;

// Unsafe version which gets rid of RefCell overheads

#[derive(Clone)]
pub struct DeferrerAux(Rc<Inner>);

struct Inner {
    queue: UnsafeCell<FnOnceQueue<Stakker>>,
}

impl DeferrerAux {
    pub(crate) fn new() -> Self {
        Self(Rc::new(Inner {
            queue: UnsafeCell::new(FnOnceQueue::new()),
        }))
    }

    pub(crate) fn swap_queue(&self, queue: &mut FnOnceQueue<Stakker>) {
        // Safety: Safe because the methods called within the unsafe
        // region do not do any operations which will attempt to get
        // another mutable reference to the queue

        // Clippy false positive: They don't overlap, guaranteed by
        // `&mut` param outside of `unsafe`
        #[allow(clippy::swap_ptr_to_ref)]
        unsafe {
            mem::swap(&mut *self.0.queue.get(), queue)
        }
    }

    #[inline]
    pub fn defer(&self, f: impl FnOnce(&mut Stakker) + 'static) {
        // Safety: Safe because the methods called within the unsafe
        // region do not do any operations which will attempt to get
        // another mutable reference to the queue
        unsafe { (*self.0.queue.get()).push(f) };
    }
}
