// Safe variant of actor: costs ~16 bytes more than minimum possible
use crate::cell::cell::{ActorCell, ActorCellOwner};
use crate::rc::count::Count;
use crate::{Core, Deferrer, Stakker};
use std::cell::Cell;
use std::rc::Rc;

// Memory overhead on 64-bit including Rc counts is around 56 +
// size-of-A.  Effectively we have to duplicate the State enum
// both inside and outside of ActorCell to make it safe.
struct ActorBox<A> {
    // 16 bytes for Rc, plus ...
    strong: Cell<Count>,          // 8
    deferrer: Deferrer,                   // 0 or 8
    inner: ActorCell<Option<A>>, // 8 + A
}

pub(crate) struct ActorRc<A: 'static>(Rc<ActorBox<A>>);

impl<A> ActorRc<A> {
    pub fn new(core: &mut Core) -> Self {
        Self(Rc::new(ActorBox {
            strong: Cell::new(Count::new()),
            inner: core.actor_maker.cell(None),
            deferrer: core.deferrer(),
        }))
    }

    #[inline]
    fn strong(&self) -> &Cell<Count> {
        &self.0.strong
    }

    pub fn strong_inc(&self) {
        self.strong().replace(self.strong().get().inc());
    }
    pub fn strong_dec(&self) -> bool {
        let (count, went_to_zero) = self.strong().get().dec();
        self.strong().replace(count);
        went_to_zero
    }

    #[inline]
    pub fn is_prep(&self, s: &Stakker) -> bool {
        !self.strong().get().is_zero() && s.actor_owner.ro(&self.0.inner).is_none()
    }

    pub fn to_ready(&self, s: &mut Stakker, val: A) {
        *s.actor_owner.rw(&self.0.inner) = Some(val);
    }
    pub fn to_zombie(&self, s: &mut Stakker) {
        *s.actor_owner.rw(&self.0.inner) = None;
    }
    pub fn borrow_ready<'a>(&'a self, o: &'a mut ActorCellOwner) -> Option<&'a mut A> {
        o.rw(&self.0.inner).as_mut()
    }

    #[inline]
    pub fn access_deferrer(&self) -> &Deferrer {
        &self.0.deferrer
    }
}

impl<A> Clone for ActorRc<A> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
