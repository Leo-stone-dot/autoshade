//! The develop and settings locks: the lock mode, the guard, the per-path lock, and the OS lock primitives.

use super::*;

/// How a surface responds when another process is mutating this photo.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DevelopLockMode {
    /// CLI, server, and worker threads queue behind the current mutation.
    Wait,
    /// Foreground GUI actions return `WouldBlock` and leave the canvas dirty.
    NoWait,
}

thread_local! {
    /// OS locks are not recursively lockable through independent handles.
    /// Compound surface saves call lower-level store writers (and a locked
    /// settings writer's load can hit the corrupt-file rescue), so
    /// same-thread nesting reuses the outer lock while other threads and
    /// processes still contend through the kernel. Keyed by lock-file path:
    /// develop locks and the settings lock share this set.
    static HELD_FILE_LOCKS: RefCell<HashSet<PathBuf>> = RefCell::new(HashSet::new());
}

struct DevelopLockGuard {
    path: PathBuf,
    file: File,
}

impl Drop for DevelopLockGuard {
    fn drop(&mut self) {
        let _ = self.file.unlock();
        HELD_FILE_LOCKS.with(|held| {
            held.borrow_mut().remove(&self.path);
        });
    }
}

/// Run one coherent per-photo store operation under a kernel-owned file lock.
/// The `.develop.lock` directory entry is persistent, but lock ownership is
/// not: the OS releases it when a process exits or is killed, so a crash
/// cannot leave a stale PID file or a permanent wait.
pub fn with_develop_lock<T, E>(
    src: &Path,
    mode: DevelopLockMode,
    f: impl FnOnce() -> Result<T, E>,
) -> Result<T, E>
where
    E: From<io::Error>,
{
    with_develop_lock_in(&store_root(), src, mode, f)
}

pub(super) fn with_develop_lock_in<T, E>(
    root: &Path,
    src: &Path,
    mode: DevelopLockMode,
    f: impl FnOnce() -> Result<T, E>,
) -> Result<T, E>
where
    E: From<io::Error>,
{
    // A session that fell back to the LEXICAL key (lock contention, or a
    // failed adoption — both deliberately stable for the session) can hold a
    // dir a concurrent process has since adopted away: every write after
    // that would land in the frozen alias backup and never be seen again.
    // The superseded marker is only trustworthy INSIDE the lock (its writer
    // holds this same lock), so probe it here and re-resolve once — the
    // canonical dir is never superseded, so one retry terminates.
    let mut f = Some(f);
    for _ in 0..2 {
        let dev = develop_dir_in(root, src);
        std::fs::create_dir_all(&dev).map_err(E::from)?;
        enum Gate<R> {
            Ran(R),
            Superseded,
            Fenced,
        }
        let ran: Result<Gate<Result<T, E>>, io::Error> =
            with_path_lock(dev.join(".develop.lock"), mode, || {
                if dev.join("superseded-by.txt").exists() {
                    return Ok(Gate::Superseded);
                }
                // The fence is checked AT THE AUTHORITY GATE, not only by the
                // memoized resolver probe (review R12-01): a session that
                // probed "no marker" before a concurrent adoption started —
                // and memoized it — must still refuse to run against the
                // half-copied dir. The resume runs OUTSIDE this lock (it
                // takes source→dest in the fixed order, in this caller's own
                // lock mode — a Wait surface queues behind a resume another
                // process is running) and the loop retries.
                if dev.join("adopting-from.txt").exists() {
                    return Ok(Gate::Fenced);
                }
                let body = f.take().expect("the develop-lock body runs once");
                Ok(Gate::Ran(body()))
            });
        match ran {
            Ok(Gate::Ran(out)) => return out,
            Ok(Gate::Superseded) => forget_resolved_key(root, src),
            Ok(Gate::Fenced) => {
                if let Err(e) = resume_marked_adoption(&dev, mode) {
                    return Err(E::from(io::Error::new(
                        e.kind(),
                        format!(
                            "this photo's develop dir is mid-adoption and finishing it failed \
                             ({e}) — the touch is refused rather than run against a fenced dir"
                        ),
                    )));
                }
            }
            Err(e) => return Err(E::from(e)),
        }
    }
    Err(E::from(io::Error::other(
        "this photo's develop directory is marked superseded by an adoption and re-resolving \
         did not converge - remove its superseded-by.txt by hand to proceed",
    )))
}

/// The shared engine of [`with_develop_lock`] and [`with_settings_lock`]: run
/// `f` under the kernel lock on `path`. Same-thread nesting on the same lock
/// path re-enters through the thread-local held set; other threads and other
/// processes contend through the kernel.
pub(super) fn with_path_lock<T, E>(
    path: PathBuf,
    mode: DevelopLockMode,
    f: impl FnOnce() -> Result<T, E>,
) -> Result<T, E>
where
    E: From<io::Error>,
{
    if HELD_FILE_LOCKS.with(|held| held.borrow().contains(&path)) {
        return f();
    }

    // truncate(false) is the INTENT, not a default: the lock lives in the
    // kernel, not in the bytes, so this file's content is irrelevant and
    // truncating it would be a pointless write against a path another process
    // may hold open. `write(true)` is required because Windows needs write
    // access on the handle it locks.
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(E::from)?;
    lock_file(&file, mode).map_err(E::from)?;
    HELD_FILE_LOCKS.with(|held| {
        held.borrow_mut().insert(path.clone());
    });
    let _guard = DevelopLockGuard { path, file };
    f()
}

/// Run one settings-file operation — a writer's read-modify-write cycle, or
/// the corrupt-file rescue — under a cross-process kernel lock
/// (`.settings.lock` in the store root). serve's old in-process
/// `SETTINGS_LOCK` Mutex serialized only its own threads: the GUI process and
/// the serve process each load-merge-save the same `autoshade.local.json`, so
/// one process's save landing between the other's load and rename was
/// silently erased — and the file carries the API keys (L01). Kernel-owned
/// like the develop lock: a crash releases it, so no stale-lock cleanup
/// exists or is needed.
pub fn with_settings_lock<T, E>(
    mode: DevelopLockMode,
    f: impl FnOnce() -> Result<T, E>,
) -> Result<T, E>
where
    E: From<io::Error>,
{
    with_settings_lock_in(&store_root(), mode, f)
}

pub(super) fn with_settings_lock_in<T, E>(
    root: &Path,
    mode: DevelopLockMode,
    f: impl FnOnce() -> Result<T, E>,
) -> Result<T, E>
where
    E: From<io::Error>,
{
    std::fs::create_dir_all(root).map_err(E::from)?;
    with_path_lock(root.join(".settings.lock"), mode, f)
}

/// The standard library owns the OS binding. Retry interrupted acquisition
/// and keep the existing contention diagnostics at the store boundary.
#[cfg(any(unix, windows))]
fn lock_file(file: &File, mode: DevelopLockMode) -> io::Result<()> {
    loop {
        let result = match mode {
            DevelopLockMode::Wait => file.lock(),
            DevelopLockMode::NoWait => file.try_lock().map_err(|error| match error {
                std::fs::TryLockError::Error(error) => error,
                std::fs::TryLockError::WouldBlock => {
                    #[cfg(unix)]
                    { io::Error::from_raw_os_error(libc::EWOULDBLOCK) }
                    #[cfg(windows)]
                    { io::Error::new(io::ErrorKind::WouldBlock, "this photo is being saved by another AutoShade process") }
                }
            }),
        };
        if !matches!(&result, Err(error) if error.kind() == io::ErrorKind::Interrupted) {
            return result;
        }
    }
}

#[cfg(not(any(unix, windows)))]
fn lock_file(_: &File, _: DevelopLockMode) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "develop locking is unsupported on this platform"))
}
