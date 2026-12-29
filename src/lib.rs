//! Single-authority lease transitions. Caller supplies trusted monotonic ticks.
//! A restart needs a new, never-reused authority incarnation.
#![forbid(unsafe_code)]
use std::num::NonZeroU64 as Id;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Busy,
    Stale,
    ClockRegression,
    InvalidDuration,
    Exhausted,
    Cancelled,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Guard {
    authority: Id,
    resource: Id,
    owner: Id,
    epoch: u64,
}

impl Guard {
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn owner(&self) -> Id {
        self.owner
    }
}

pub struct Lease {
    authority: Id,
    resource: Id,
    owner: Option<Id>,
    epoch: u64,
    last: u64,
    expires: u64,
}

impl Lease {
    pub fn new(authority: Id, resource: Id) -> Self {
        Self {
            authority,
            resource,
            owner: None,
            epoch: 0,
            last: 0,
            expires: 0,
        }
    }

    fn advance(&mut self, now: u64) -> Result<(), Error> {
        if now < self.last {
            return Err(Error::ClockRegression);
        }
        self.last = now;
        if now >= self.expires {
            self.owner = None;
        }
        Ok(())
    }

    fn deadline(now: u64, ttl: u64) -> Result<u64, Error> {
        if ttl == 0 {
            return Err(Error::InvalidDuration);
        }
        now.checked_add(ttl).ok_or(Error::Exhausted)
    }

    pub fn acquire(
        &mut self,
        owner: Id,
        now: u64,
        ttl: u64,
        cancelled: bool,
    ) -> Result<Guard, Error> {
        self.advance(now)?;
        if cancelled {
            return Err(Error::Cancelled);
        }
        if self.owner.is_some() {
            return Err(Error::Busy);
        }
        let expires = Self::deadline(now, ttl)?;
        self.epoch = self.epoch.checked_add(1).ok_or(Error::Exhausted)?;
        self.owner = Some(owner);
        self.expires = expires;
        Ok(Guard {
            authority: self.authority,
            resource: self.resource,
            owner,
            epoch: self.epoch,
        })
    }

    pub fn validate(&mut self, g: &Guard, now: u64) -> Result<(), Error> {
        self.advance(now)?;
        if self.authority != g.authority
            || self.resource != g.resource
            || self.epoch != g.epoch
            || self.owner != Some(g.owner)
        {
            return Err(Error::Stale);
        }
        Ok(())
    }

    pub fn renew(&mut self, g: &Guard, now: u64, ttl: u64) -> Result<u64, Error> {
        self.validate(g, now)?;
        self.expires = self.expires.max(Self::deadline(now, ttl)?);
        Ok(self.expires)
    }

    pub fn release(&mut self, g: &Guard, now: u64) -> Result<(), Error> {
        self.validate(g, now)?;
        self.owner = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn id(v: u64) -> Id {
        Id::new(v).unwrap()
    }
    fn lease() -> Lease {
        Lease::new(id(1), id(2))
    }
    #[test]
    fn delayed_release_and_renew() {
        let mut a = lease();
        let old = a.acquire(id(3), 0, 5, false).unwrap();
        assert_eq!(a.acquire(id(4), 4, 1, false), Err(Error::Busy));
        assert_eq!(a.renew(&old, 5, 9), Err(Error::Stale));
        let new = a.acquire(id(3), 5, 3, false).unwrap();
        assert!(new.epoch() > old.epoch());
        assert_eq!(a.release(&old, 6), Err(Error::Stale));
        assert_eq!(a.renew(&new, 6, 8), Ok(14));
        assert_eq!(a.renew(&new, 7, 1), Ok(14));
        a.release(&new, 13).unwrap();
        assert_eq!(a.validate(&new, 13), Err(Error::Stale));
    }
    #[test]
    fn scoped() {
        let g = lease().acquire(id(3), 0, 3, false).unwrap();
        for mut a in [Lease::new(id(1), id(4)), Lease::new(id(2), id(2))] {
            let _current = a.acquire(id(3), 0, 3, false).unwrap();
            assert_eq!(a.release(&g, 1), Err(Error::Stale));
        }
    }
    #[test]
    fn bounds() {
        let mut a = lease();
        assert_eq!(a.acquire(id(1), 7, 2, true), Err(Error::Cancelled));
        assert_eq!(a.acquire(id(1), 6, 2, false), Err(Error::ClockRegression));
        assert_eq!(a.acquire(id(1), 7, 0, false), Err(Error::InvalidDuration));
        assert_eq!(a.acquire(id(1), 7, u64::MAX, false), Err(Error::Exhausted));
        a.epoch = u64::MAX;
        assert_eq!(a.acquire(id(1), 7, 1, false), Err(Error::Exhausted));
    }
}
pub mod queue;
