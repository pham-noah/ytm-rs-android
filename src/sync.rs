//! See `docs/adr/0013-poison-proof-locks.md`.

use std::sync::{Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// `m.lock()` that survives a panicked holder.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `r.read()` that survives a panicked holder.
pub(crate) fn read<T>(r: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    r.read().unwrap_or_else(|e| e.into_inner())
}

/// `r.write()` that survives a panicked holder.
pub(crate) fn write<T>(r: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    r.write().unwrap_or_else(|e| e.into_inner())
}
