//! Parallel motion instances (docs/design/code-mods-0.4-animation.md §5.4,
//! §19). A mod that declares `motion-workers = K` in `[limits]` (its
//! instances keep no per-actor state: that travels in the state blobs) gets
//! up to K motion instances, capped by the engine's `MotionWorkers`. A call
//! with two actors or more is split between them in contiguous runs, each
//! run on its own thread at once; results, keys and rig commands come back
//! in actor order. Each instance is its own owner (`OwnerScope::worker`):
//! a worker that traps is dropped alone and the main instance goes on.
//!
//! Spatial queries: the engine lends its physics queries to the calling
//! thread only, so a worker's ray and sweep batches are sent to the calling
//! thread, which answers them while it waits ([`serve`]).

use crate::phase4a::{CapsuleSweep, Phase4aHost, Ray, RayHit, SweepHit};
use std::cell::RefCell;
use std::sync::mpsc;

/// The most motion instances a mod runs.
pub const MAX_MOTION_WORKERS: usize = 4;

pub(crate) enum Query {
    Rays(Vec<Ray>),
    Sweeps(Vec<CapsuleSweep>),
}

pub(crate) enum Reply {
    Rays(Vec<Option<RayHit>>),
    Sweeps(Vec<Option<SweepHit>>),
}

pub(crate) type Request = (Query, mpsc::SyncSender<Reply>);

thread_local! {
    static BROKER: RefCell<Option<mpsc::Sender<Request>>> = const { RefCell::new(None) };
}

/// On a worker thread, send `query` to the calling thread and wait for its
/// answer; `None` on any other thread (or when the calling thread is gone).
pub(crate) fn brokered(query: Query) -> Option<Reply> {
    let sender = BROKER.with(|b| b.borrow().clone())?;
    let (tx, rx) = mpsc::sync_channel(1);
    sender.send((query, tx)).ok()?;
    rx.recv().ok()
}

/// Run `f` on this (worker) thread with its queries sent through `sender`.
pub(crate) fn with_broker<T>(sender: mpsc::Sender<Request>, f: impl FnOnce() -> T) -> T {
    BROKER.with(|b| *b.borrow_mut() = Some(sender));
    let out = f();
    BROKER.with(|b| b.borrow_mut().take());
    out
}

/// Answer the workers' queries on the calling thread until every worker has
/// let go of its sender.
pub(crate) fn serve(host: &dyn Phase4aHost, requests: mpsc::Receiver<Request>) -> usize {
    let mut served = 0;
    for (query, reply) in requests {
        let answer = match query {
            Query::Rays(rays) => Reply::Rays(host.raycast_batch(&rays)),
            Query::Sweeps(sweeps) => Reply::Sweeps(host.sweep_batch(&sweeps)),
        };
        let _ = reply.send(answer);
        served += 1;
    }
    served
}

/// Split `n` items into at most `parts` contiguous runs of nearly equal
/// size: each run's start and end.
pub fn split(n: usize, parts: usize) -> Vec<(usize, usize)> {
    let parts = parts.clamp(1, n.max(1));
    let (base, extra) = (n / parts, n % parts);
    let mut out = Vec::with_capacity(parts);
    let mut start = 0;
    for i in 0..parts {
        let len = base + usize::from(i < extra);
        out.push((start, start + len));
        start += len;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phase4a::Phase4aAction;

    #[test]
    fn runs_are_contiguous_and_balanced() {
        assert_eq!(split(5, 2), vec![(0, 3), (3, 5)]);
        assert_eq!(split(2, 4), vec![(0, 1), (1, 2)], "no empty runs");
        assert_eq!(split(0, 3), vec![(0, 0)]);
        assert_eq!(split(7, 3), vec![(0, 3), (3, 5), (5, 7)]);
    }

    struct Ground;
    impl Phase4aHost for Ground {
        fn apply_actions(&self, _actions: &[Phase4aAction]) {}
        fn raycast_batch(&self, rays: &[Ray]) -> Vec<Option<RayHit>> {
            // Answers only on the thread that owns the queries.
            assert_eq!(std::thread::current().name(), Some("owner"));
            rays.iter()
                .map(|r| {
                    Some(RayHit {
                        point: r.to,
                        normal: [0.0, 0.0, 1.0],
                        distance: 1.0,
                        actor: None,
                    })
                })
                .collect()
        }
    }

    #[test]
    fn workers_queries_are_answered_on_the_calling_thread() {
        let owner = std::thread::Builder::new()
            .name("owner".into())
            .spawn(|| {
                let (tx, rx) = mpsc::channel::<Request>();
                std::thread::scope(|s| {
                    for i in 0..3 {
                        let tx = tx.clone();
                        s.spawn(move || {
                            with_broker(tx, || {
                                let ray = Ray {
                                    from: [0.0; 3],
                                    to: [i as f32, 0.0, 0.0],
                                    mask: Default::default(),
                                    ignore_actor: 0,
                                };
                                let Some(Reply::Rays(hits)) = brokered(Query::Rays(vec![ray]))
                                else {
                                    panic!("no answer")
                                };
                                assert_eq!(hits[0].unwrap().point[0], i as f32);
                            })
                        });
                    }
                    drop(tx);
                    serve(&Ground, rx)
                })
            })
            .unwrap();
        assert_eq!(owner.join().unwrap(), 3);
        assert!(
            brokered(Query::Sweeps(Vec::new())).is_none(),
            "not a worker thread"
        );
    }
}
