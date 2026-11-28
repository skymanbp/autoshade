//! The SPEND LEDGER and the CANCEL flag of every model request (the AI
//! workshop's contract, 2026-11-28; usable by any caller).
//!
//! The ledger counts the model requests actually SENT, by role, at the send
//! points themselves: each POST of [`super::post_ai_json_with`] (the analysis
//! role's HTTP route), each spawn of the `claude` CLI (its subscription
//! route), and each POST of an image endpoint (`generative`). It counts
//! calls, never money. [`snapshot`] reads the process-wide total; a
//! [`Ledger`] made for one conversation counts only what is sent on the
//! thread while it is in [`Ledger::scope`].
//!
//! A [`Cancel`] is a shared flag. While a caller runs inside
//! [`Cancel::scope`], every model call checks it before it starts ([`check`]
//! answers [`AdvisorError::Cancelled`]), and a running `claude` child — or any
//! sidecar run through `denoise::bounded_child_output` — is killed at its next
//! poll. A caller that installs no scope is never cancelled: today's
//! behaviour.
//!
//! Both are THREAD-SCOPED on purpose: every model call of this code base runs
//! on the thread that asked for it (the edit loop, the judge, the planner, the
//! retouch spot finder), so a scope installed around the work reaches every
//! send point under it without a parameter through each signature between.
//! A scope ends when its closure returns or unwinds.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use super::AdvisorError;

/// Whose request: the analysis role (every large-model call but image
/// generation) or the image role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Analysis,
    Image,
}

/// How many requests were sent, per role.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spend {
    pub analysis: u64,
    pub image: u64,
}

impl Spend {
    /// Both roles together.
    pub fn total(&self) -> u64 {
        self.analysis + self.image
    }

    /// What was sent since `earlier`.
    pub fn since(&self, earlier: Spend) -> Spend {
        Spend { analysis: self.analysis.saturating_sub(earlier.analysis), image: self.image.saturating_sub(earlier.image) }
    }
}

#[derive(Default)]
struct Counts([AtomicU64; 2]);

impl Counts {
    fn add(&self, role: Role) {
        self.0[role as usize].fetch_add(1, Ordering::Relaxed);
    }

    fn read(&self) -> Spend {
        Spend { analysis: self.0[0].load(Ordering::Relaxed), image: self.0[1].load(Ordering::Relaxed) }
    }
}

static PROCESS: Counts = Counts([AtomicU64::new(0), AtomicU64::new(0)]);

thread_local! {
    static LEDGERS: RefCell<Vec<Arc<Counts>>> = const { RefCell::new(Vec::new()) };
    static CANCELS: RefCell<Vec<Arc<AtomicBool>>> = const { RefCell::new(Vec::new()) };
}

/// Every request this process has sent, per role.
pub fn snapshot() -> Spend {
    PROCESS.read()
}

/// One send, at a send point: the process total and every ledger in scope on
/// this thread.
pub(crate) fn record(role: Role) {
    PROCESS.add(role);
    LEDGERS.with(|l| l.borrow().iter().for_each(|c| c.add(role)));
}

/// A ledger of its own — one conversation's — counting the requests sent on
/// this thread inside [`Ledger::scope`]. Clones share the counts.
#[derive(Clone, Default)]
pub struct Ledger(Arc<Counts>);

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    /// The requests counted so far.
    pub fn snapshot(&self) -> Spend {
        self.0.read()
    }

    /// Run `f` with this ledger counting every request sent on this thread.
    pub fn scope<T>(&self, f: impl FnOnce() -> T) -> T {
        LEDGERS.with(|l| l.borrow_mut().push(Arc::clone(&self.0)));
        let _pop = Pop(&LEDGERS);
        f()
    }
}

/// A stop request shared between the one who asks (a Stop button, a test)
/// and the work it stops. Clones share the flag; it never resets.
#[derive(Clone, Default, Debug)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn new() -> Self {
        Self::default()
    }

    /// A cancel over a flag the caller already holds — the desktop app's
    /// status-bar ✕ and its generative workers share one `AtomicBool`, and the
    /// AI analysis it stops reads it through this.
    pub fn sharing(flag: Arc<AtomicBool>) -> Self {
        Self(flag)
    }

    /// Ask the work to stop: no further model call starts, a running child is
    /// killed at its next poll.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    /// [`AdvisorError::Cancelled`] once cancelled.
    pub fn check(&self) -> Result<(), AdvisorError> {
        if self.is_cancelled() { Err(AdvisorError::Cancelled) } else { Ok(()) }
    }

    /// Run `f` with this flag watched by every model call and child poll on
    /// this thread (see the module docs).
    pub fn scope<T>(&self, f: impl FnOnce() -> T) -> T {
        CANCELS.with(|c| c.borrow_mut().push(Arc::clone(&self.0)));
        let _pop = Pop(&CANCELS);
        f()
    }
}

/// Is any cancel in scope on this thread raised?
pub(crate) fn cancelled() -> bool {
    CANCELS.with(|c| c.borrow().iter().any(|f| f.load(Ordering::SeqCst)))
}

/// The check every model call makes before it starts.
pub(crate) fn check() -> Result<(), AdvisorError> {
    if cancelled() { Err(AdvisorError::Cancelled) } else { Ok(()) }
}

/// Pops the scope it guards, on return and on unwind alike.
struct Pop<T: 'static>(&'static std::thread::LocalKey<RefCell<Vec<T>>>);

impl<T: 'static> Drop for Pop<T> {
    fn drop(&mut self) {
        self.0.with(|v| {
            v.borrow_mut().pop();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scoped ledger counts its own thread's sends and nothing outside its
    /// scope; nested ledgers both count. Catches: counting into the process
    /// total only (the scoped count stays 0), or leaving the scope installed
    /// after it returns (the send after it is counted too).
    #[test]
    fn a_ledger_counts_the_sends_inside_its_scope_per_role() {
        let outer = Ledger::new();
        let inner = Ledger::new();
        outer.scope(|| {
            record(Role::Analysis);
            inner.scope(|| record(Role::Image));
        });
        record(Role::Analysis);
        assert_eq!(outer.snapshot(), Spend { analysis: 1, image: 1 });
        assert_eq!(inner.snapshot(), Spend { analysis: 0, image: 1 });
    }

    /// A raised cancel is seen only inside its scope, and a scope that ends
    /// by a panic is popped. Catches: a global flag (the check outside the
    /// scope would fail), or a scope left behind by an unwind.
    #[test]
    fn a_cancel_is_seen_inside_its_scope_only_and_survives_an_unwind() {
        let c = Cancel::new();
        c.cancel();
        assert!(check().is_ok(), "no scope, no cancel: today's behaviour");
        assert!(matches!(c.scope(check), Err(AdvisorError::Cancelled)));
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.scope(|| panic!("unwind through the scope"))));
        assert!(!cancelled(), "the unwound scope was popped");
    }
}
