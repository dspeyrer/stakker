use std::cell::Cell;
use std::marker::PhantomData;
use std::ptr::NonNull;
use crate::cell::cell::{ActorCell, ActorCellOwner};
use crate::{Core, Deferrer, Stakker};
use static_assertions::const_assert;
use std::mem::{size_of, MaybeUninit};

pub(crate) struct MinRc<T: ?Sized> {
    pub ptr: NonNull<MinRcBox<T>>,
    // Use *const to make it !Send and !Sync
    phantomdata: PhantomData<*const T>,
}

pub struct MinRcBox<T: ?Sized> {
    pub count: Cell<usize>,
    pub inner: T,
}

impl<T> MinRc<T> {
    #[inline]
    pub fn new(val: T) -> Self {
        Self {
            ptr: NonNull::new(Box::into_raw(Box::new(MinRcBox {
                count: Cell::new(1),
                inner: val,
            })))
            .unwrap(),
            phantomdata: PhantomData,
        }
    }
}

impl<T: ?Sized> MinRc<T> {
    #[inline]
    fn rcbox(&self) -> &MinRcBox<T> {
        // Safe because MinRcBox is not freed until last ref has gone
        unsafe { self.ptr.as_ref() }
    }

    #[inline]
    pub fn inner(&self) -> &T {
        &self.rcbox().inner
    }
}

impl<T: ?Sized> Clone for MinRc<T> {
    fn clone(&self) -> Self {
        let rcbox = self.rcbox();
        rcbox.count.replace(rcbox.count.get().saturating_add(1));
        Self {
            ptr: self.ptr,
            phantomdata: PhantomData,
        }
    }
}

impl<T: ?Sized> Drop for MinRc<T> {
    fn drop(&mut self) {
        // Locks on max value.  So this leaks the memory, which is
        // safe.  This can only happen if someone has already leaked
        // ~2**64 references to this instance (on 64-bit).
        let rcbox = self.rcbox();
        let (count, went_to_zero) = match rcbox.count.get() {
            1 => (0, true),
            0 => (0, false),
            std::usize::MAX => (std::usize::MAX, false),
            v => (v - 1, false),
        };
        rcbox.count.replace(count);

        if went_to_zero {
            // Safe because we drop this just once, when the final
            // reference is released
            unsafe { drop(Box::from_raw(self.ptr.as_mut())) }
        }
    }
}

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
