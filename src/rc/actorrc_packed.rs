// Variant of ActorRc using our own Rc implementation (MinRc).  Saves
// 8 bytes compared to safe version because we can pack the state into
// the count value.
//
// TODO: We could save another 8 bytes by using ptr::read/write
// instead of the Inner enum.  However that is impossible right now
// because `union` only supports Copy types.  Also maybe better make
// that a separate implementation because the unsafe review would be
// harder (i.e. some people would prefer this one).

use crate::cell::cell::{ActorCell, ActorCellOwner};
use crate::rc::minrc::MinRc;
use crate::{Core, Deferrer, Stakker};
use static_assertions::const_assert;
use std::cell::Cell;
use std::mem::{size_of, MaybeUninit};

// Memory overhead on 64-bit is around 40 to 64 + size-of-A.  We still
// have the State enum info duplicated both inside and outside of
// ActorCell (outside it's packed in CountAndState, inside it's an
// 8-byte enum discriminant).
//
// The decision about what goes inside or outside the ActorCell is
// critical.  Anything outside can be accessed without needing a
// Stakker reference, e.g. drop() or clone() or owned() or any other
// calls that don't have Stakker access.
//
// - `strong` is outside because owned/drop need it.  It could be put
// inside but that would rely on slower deferred calls to do inc/dec.
//
// - `deferrer` is outside because drop needs it.  It is also useful
// for user-side drop handlers, through the Actor::defer call.
//
// - `notify` is outside because of separation of concerns.  Putting
// it inside and making it part of the actor interface, and letting
// the actor optimise that might be possible, but this makes testing
// harder since every actor might handle `notify` differently, or even
// have it hardcoded.  So it is best that notify remains outside the
// implementation of the actor.
pub(crate) struct ActorBox<A> {
    pub strong: Cell<usize>,
    pub deferrer: Deferrer,
    pub inner: ActorCell<MaybeUninit<A>>,
}

const_assert!(size_of::<Deferrer>() <= size_of::<usize>());

pub(crate) struct ActorRc<A: 'static>(pub(crate) MinRc<ActorBox<A>>);

impl<A> ActorRc<A> {
    pub fn new(core: &mut Core) -> Self {
        Self(MinRc::new(ActorBox {
            strong: Cell::new(0),
            deferrer: core.deferrer(),
            inner: core.actor_maker.cell(MaybeUninit::uninit()),
        }))
    }

    // Accessors for convenience
    #[inline]
    fn strong(&self) -> &Cell<usize> {
        &self.0.inner().strong
    }
    #[inline]
    fn inner(&self) -> &ActorCell<MaybeUninit<A>> {
        &self.0.inner().inner
    }
    #[inline]
    pub fn access_deferrer(&self) -> &Deferrer {
        &self.0.inner().deferrer
    }

    pub fn strong_inc(&self) {
        let cnt = self.strong();
        cnt.set(cnt.get().saturating_add(1));
    }
    pub fn strong_dec(&self) -> bool {
        let cnt = self.strong();

        if cnt.get() == 0 || cnt.get() == usize::MAX {
            false
        } else {
            let val = cnt.get() - 1;
            cnt.set(val);
            val == 0
        }
    }

    #[inline]
    pub fn is_ready(&self) -> bool {
        self.strong().get() != 0
    }

    pub fn to_ready(&self, s: &mut Stakker, val: A) {
        s.actor_owner.rw(self.inner()).write(val);
    }

    pub unsafe fn to_zombie(&self, s: &mut Stakker) {
        s.actor_owner.rw(self.inner()).assume_init_drop();
    }

    pub fn borrow_ready<'a>(&'a self, o: &'a mut ActorCellOwner) -> Option<&'a mut A> {
        if self.is_ready() {
            Some(unsafe { o.rw(self.inner()).assume_init_mut() })
        } else {
            None
        }
    }
}

impl<A> Clone for ActorRc<A> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
