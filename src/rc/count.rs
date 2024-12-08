// If the count reaches the maximum value, it locks there and never
// decreases, possibly leaking the ActorBox memory if there are any
// weak reference cycles.  However the only way to get a count that
// high is by the coder leaking actor references, which means there
// are much bigger problems.  Leaking memory is safe in any case.
#[derive(Copy, Clone)]
pub(crate) struct Count(usize);

impl Count {
    pub fn new() -> Self {
        // Start at count of 0
        Self(0)
    }

	#[inline]
	pub fn is_zero(self) -> bool {
		self.0 == 0
	}

    #[inline]
    pub fn inc(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    #[inline]
    pub fn dec(self) -> (Self, bool) {
        if self.is_zero() || self.0 == usize::MAX {
            (self, false)
        } else {
            let val = self.0 - 1;
            (Self(val), val == 0)
        }
    }
}
