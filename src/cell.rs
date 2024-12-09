// TCell-based cells
use qcell::{TCell, TCellOwner};

pub(crate) struct ActorMarker;
pub(crate) type ActorCell<T> = TCell<ActorMarker, T>;
pub(crate) struct ActorCellMaker;
pub(crate) type ActorCellOwner = TCellOwner<ActorMarker>;

impl ActorCellMaker {
    #[inline]
    pub fn cell<T>(&self, value: T) -> ActorCell<T> {
        TCell::new(value)
    }
}

pub(crate) fn new_actor_cell_owner() -> (ActorCellOwner, ActorCellMaker) {
    (TCellOwner::new(), ActorCellMaker)
}
