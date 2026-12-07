// SPDX-License-Identifier: Apache-2.0 OR MIT
// SPDX-FileCopyrightText: 2026 libmypaint contributors

use rayon::{ThreadPool, ThreadPoolBuilder, prelude::*};
use std::{
    cell::Cell,
    sync::{Arc, Mutex, OnceLock, PoisonError, Weak},
    thread::{self, JoinHandle},
};

use super::{RangeInclusive, Visit, c_int, c_void, layout};
use crate::ffi::tiled_sampling::surface_queue;

std::thread_local! {
    static WORKER_ID: Cell<c_int> = const { Cell::new(0) };
}

pub(in crate::ffi) fn thread_id() -> c_int {
    WORKER_ID.get()
}

struct Workers {
    pool: Option<ThreadPool>,
    threads: Vec<JoinHandle<()>>,
}

static SHARED: Mutex<Weak<Workers>> = Mutex::new(Weak::new());

impl Workers {
    fn new() -> Self {
        let limit = layout.max_threads.max(1) as usize;
        let count = std::env::var("RAYON_NUM_THREADS")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|&count| count > 0)
            .unwrap_or_else(|| thread::available_parallelism().map_or(1, usize::from))
            .min(limit);
        let mut threads = Vec::new();
        let pool = if count > 1 {
            ThreadPoolBuilder::new()
                .num_threads(count)
                .start_handler(|index| WORKER_ID.set(index as c_int))
                .spawn_handler(|worker| {
                    threads.push(thread::Builder::new().spawn(|| worker.run())?);
                    Ok(())
                })
                .build()
                .ok()
        } else {
            None
        };
        Self { pool, threads }
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        // Release the cached weak reference unless another surface has
        // already created a replacement pool.
        {
            let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
            if core::ptr::eq(shared.as_ptr(), self) {
                *shared = Weak::new();
            }
        }
        // Signal termination, then wait for code executing inside the shared
        // library to finish before the last owning surface is destroyed.
        drop(self.pool.take());
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

#[derive(Default)]
pub(in crate::ffi) struct PoolLease(OnceLock<Arc<Workers>>);

impl PoolLease {
    fn workers(&self) -> &Arc<Workers> {
        self.0.get_or_init(|| {
            let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
            shared.upgrade().unwrap_or_else(|| {
                let workers = Arc::new(Workers::new());
                *shared = Arc::downgrade(&workers);
                workers
            })
        })
    }
}

struct TileJob {
    visit: Visit,
    context: *const c_void,
}

// SAFETY: The caller guarantees that the borrowed context can be used by
// concurrent visits to distinct indices. install joins those visits before
// the caller can release the context.
unsafe impl Sync for TileJob {}

impl TileJob {
    unsafe fn visit(&self, index: c_int) {
        unsafe { (self.visit)(self.context, index) };
    }
}

pub(super) unsafe fn for_each(
    surface: *mut c_void,
    indices: RangeInclusive<c_int>,
    concurrent: bool,
    visit: Visit,
    context: *const c_void,
) {
    if concurrent {
        let lease = unsafe { &(*surface_queue(surface)).1 };
        // Keep the pool alive until install returns on the calling thread.
        let workers = Arc::clone(lease.workers());
        if let Some(pool) = &workers.pool {
            let job = TileJob { visit, context };
            pool.install(|| {
                indices
                    .into_par_iter()
                    .for_each(|index| unsafe { job.visit(index) })
            });
            return;
        }
    }
    for index in indices {
        unsafe { visit(context, index) };
    }
}
