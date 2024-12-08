// Safe variant of actor: costs ~16 bytes more than minimum possible
use crate::actor::State;
use crate::cell::cell::{ActorCell, ActorCellOwner};
use crate::rc::count::CountAndState;
use crate::{Core, Deferrer, Stakker};
use std::cell::Cell;
use std::mem;
use std::rc::Rc;

// Memory overhead on 64-bit including Rc counts is around 56 +
// size-of-A.  Effectively we have to duplicate the State enum
// both inside and outside of ActorCell to make it safe.
struct ActorBox<A> {
    // 16 bytes for Rc, plus ...
    strong: Cell<CountAndState>,          // 8
    deferrer: Deferrer,                   // 0 or 8
    inner: ActorCell<Inner<A>>, // 8 + A
}

enum Inner<A> {
    Prep,
    Ready(A),
    Zombie,
}

pub(crate) struct ActorRc<A: 'static>(Rc<ActorBox<A>>);

impl<A> ActorRc<A> {
    pub fn new(core: &mut Core) -> Self {
        Self(Rc::new(ActorBox {
            strong: Cell::new(CountAndState::new()),
            inner: core.actor_maker.cell(Inner::Prep),
            deferrer: core.deferrer(),
        }))
    }

    #[inline]
    fn strong(&self) -> &Cell<CountAndState> {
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
    pub fn is_zombie(&self) -> bool {
        self.strong().get().is_zombie()
    }
    #[inline]
    pub fn is_prep(&self) -> bool {
        self.strong().get().is_prep()
    }

    pub fn to_ready(&self, s: &mut Stakker, val: A) {
        let inner = s.actor_owner.rw(&self.0.inner);
        match mem::replace(inner, Inner::Ready(val)) {
            Inner::Prep => {
                self.strong()
                    .replace(self.strong().get().set_state(State::Ready));
            }
            Inner::Ready(_) => panic!("Actor::to_ready() called twice"),
            Inner::Zombie => *inner = Inner::Zombie,
        }
    }
    pub fn to_zombie(&self, s: &mut Stakker) {
        self.strong()
            .replace(self.strong().get().set_state(State::Zombie));
        *s.actor_owner.rw(&self.0.inner) = Inner::Zombie;
    }
    pub fn borrow_ready<'a>(&'a self, o: &'a mut ActorCellOwner) -> Option<&'a mut A> {
        match o.rw(&self.0.inner) {
            Inner::Ready(ref mut val) => Some(val),
            _ => None,
        }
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
