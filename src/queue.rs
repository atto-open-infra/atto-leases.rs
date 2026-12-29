//! Scheduler-driven FIFO for one authority and resource. The driver calls
//! ready after release, cancellation and timer ticks. Wakeups carry no grant.
use super::{Error, Guard, Id, Lease};
use std::{
    collections::VecDeque,
    sync::{Arc, Weak},
};
#[derive(Debug, PartialEq, Eq)]
pub enum QueueError {
    Full,
    Expired,
    Invalid,
    Lease(Error),
}
impl From<Error> for QueueError {
    fn from(e: Error) -> Self {
        Self::Lease(e)
    }
}
type Result<T> = std::result::Result<T, QueueError>;

/// Non-copyable. Drop to cancel. The authority stores only a weak reference.
#[derive(Debug)]
pub struct Ticket(Arc<Entry>);
#[derive(Debug)]
struct Entry {
    owner: Id,
    deadline: u64,
    ttl: u64,
    seq: u64,
}
impl Ticket {
    pub fn wake_id(&self) -> u64 {
        self.0.seq
    }
}
pub struct Queue {
    lease: Lease,
    capacity: usize,
    next: u64,
    waiters: VecDeque<Weak<Entry>>,
}
impl Queue {
    pub fn new(authority: Id, resource: Id, capacity: usize) -> Result<Self> {
        if !(1..=4096).contains(&capacity) {
            return Err(QueueError::Invalid);
        }
        Ok(Self {
            lease: Lease::new(authority, resource),
            capacity,
            next: 0,
            waiters: VecDeque::new(),
        })
    }
    fn prune(&mut self, now: u64) -> Result<()> {
        self.lease.advance(now)?;
        self.waiters
            .retain(|w| w.upgrade().is_some_and(|e| now < e.deadline));
        Ok(())
    }
    pub fn enqueue(&mut self, owner: Id, now: u64, deadline: u64, ttl: u64) -> Result<Ticket> {
        self.prune(now)?;
        if now >= deadline {
            return Err(QueueError::Expired);
        }
        Lease::deadline(deadline - 1, ttl)?;
        if self.waiters.len() >= self.capacity {
            return Err(QueueError::Full);
        }
        self.next = self.next.checked_add(1).ok_or(Error::Exhausted)?;
        let entry = Arc::new(Entry {
            owner,
            deadline,
            ttl,
            seq: self.next,
        });
        self.waiters.push_back(Arc::downgrade(&entry));
        Ok(Ticket(entry))
    }
    /// Hint for the driver, scoped to this queue. Re-check when the task resumes.
    pub fn ready(&mut self, now: u64) -> Result<Option<u64>> {
        self.prune(now)?;
        if self.lease.owner.is_some() {
            return Ok(None);
        }
        Ok(self.waiters.front().and_then(Weak::upgrade).map(|e| e.seq))
    }
    /// Only the live head can turn a wake into a grant. No grant is held while
    /// waiting for a task to resume. Reusing a claimed or retired ticket fails.
    pub fn claim(&mut self, ticket: &Ticket, now: u64) -> Result<Option<Guard>> {
        self.prune(now)?;
        let e = &ticket.0;
        if now >= e.deadline {
            return Err(QueueError::Expired);
        }
        let token = Arc::downgrade(e);
        let index = self
            .waiters
            .iter()
            .position(|w| w.ptr_eq(&token))
            .ok_or(QueueError::Invalid)?;
        if index != 0 || self.lease.owner.is_some() {
            return Ok(None);
        }
        let guard = self.lease.acquire(e.owner, now, e.ttl, false)?;
        self.waiters.pop_front();
        Ok(Some(guard))
    }
    pub fn release(&mut self, guard: &Guard, now: u64) -> Result<()> {
        self.lease.release(guard, now)?;
        Ok(())
    }
    pub fn renew(&mut self, guard: &Guard, now: u64, ttl: u64) -> Result<u64> {
        Ok(self.lease.renew(guard, now, ttl)?)
    }
    pub fn validate(&mut self, guard: &Guard, now: u64) -> Result<()> {
        self.lease.validate(guard, now)?;
        Ok(())
    }
    /// Host-only retirement after the scheduler fences new admission for this
    /// unique owner incarnation. Never recycle owner IDs during this authority.
    pub fn retire(&mut self, owner: Id, now: u64) -> Result<()> {
        self.prune(now)?;
        self.waiters
            .retain(|w| w.upgrade().is_some_and(|e| e.owner != owner));
        if self.lease.owner == Some(owner) {
            self.lease.owner = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn id(i: u64) -> Id {
        Id::new(i).unwrap()
    }
    fn queue() -> Queue {
        Queue::new(id(1), id(2), 2).unwrap()
    }
    #[test]
    fn cancelled_after_wakeup() {
        let mut q = queue();
        let a = q.enqueue(id(3), 0, 10, 3).unwrap();
        let b = q.enqueue(id(4), 0, 10, 3).unwrap();
        assert!(matches!(q.enqueue(id(5), 0, 10, 3), Err(QueueError::Full)));
        assert_eq!(q.ready(0), Ok(Some(a.wake_id())));
        assert_eq!(q.claim(&b, 0), Ok(None));
        drop(a);
        assert_eq!(q.ready(1), Ok(Some(b.wake_id())));
        let g = q.claim(&b, 1).unwrap().unwrap();
        assert_eq!(g.epoch(), 1);
        assert_eq!(q.claim(&b, 1), Err(QueueError::Invalid));
    }
    #[test]
    fn deadlines_and_retirement() {
        let mut q = queue();
        let a = q.enqueue(id(3), 0, 10, 3).unwrap();
        let g = q.claim(&a, 0).unwrap().unwrap();
        let b = q.enqueue(id(4), 0, 3, 9).unwrap();
        let c = q.enqueue(id(5), 0, 10, 9).unwrap();
        assert_eq!(q.ready(2), Ok(None));
        assert_eq!(q.claim(&b, 3), Err(QueueError::Expired));
        let h = q.claim(&c, 3).unwrap().unwrap();
        assert_eq!(q.release(&g, 3), Err(QueueError::Lease(Error::Stale)));
        let d = q.enqueue(id(5), 3, 10, 9).unwrap();
        q.retire(id(5), 4).unwrap();
        assert_eq!(q.claim(&d, 4), Err(QueueError::Invalid));
        assert_eq!(q.renew(&h, 4, 3), Err(QueueError::Lease(Error::Stale)));
    }
    #[test]
    fn foreign_ticket_and_overflow() {
        let mut q = queue();
        let ticket = queue().enqueue(id(3), 0, 3, 1).unwrap();
        let _local = q.enqueue(id(3), 0, 3, 1).unwrap();
        assert_eq!(q.claim(&ticket, 1), Err(QueueError::Invalid));
        assert!(matches!(
            q.enqueue(id(3), 1, u64::MAX, 2),
            Err(QueueError::Lease(Error::Exhausted))
        ));
    }
}
