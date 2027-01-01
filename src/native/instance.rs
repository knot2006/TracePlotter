//! Keeps a second launch from opening the same sessions while the first is in the tray.

#[cfg(windows)]
use windows_sys::Win32::Foundation::HANDLE;

#[cfg(windows)]
pub(super) struct Instance {
    mutex: HANDLE,
    show_event: Option<HANDLE>,
    stop_event: Option<HANDLE>,
    watcher: Option<std::thread::JoinHandle<()>>,
}

#[cfg(not(windows))]
pub(super) struct Instance {
    lock: std::fs::File,
    sock_path: std::path::PathBuf,
    listener: Option<std::os::unix::net::UnixListener>,
    stopping: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    watcher: Option<std::thread::JoinHandle<()>>,
}

impl Instance {
    pub fn acquire() -> std::io::Result<Option<Self>> {
        #[cfg(windows)]
        {
            Self::named(&Self::mutex_name())
        }
        #[cfg(not(windows))]
        {
            std::fs::create_dir_all(crate::data_dir())?;
            Self::at(&Self::lock_path())
        }
    }

    pub fn listen_for_show(&mut self, on_show: impl Fn() + Send + 'static) {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
            use windows_sys::Win32::System::Threading::{
                CreateEventW, INFINITE, WaitForMultipleObjects,
            };
            let (Some(show), None) = (self.show_event, self.watcher.as_ref()) else {
                return;
            };
            // Safety: unnamed manual-reset event, owned until Drop closes it after joining.
            let stop = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
            if stop.is_null() {
                return;
            }
            self.stop_event = Some(stop);
            // Pass raw handle integers so the closure is Send without a custom Send impl.
            let (show, stop) = (show as usize, stop as usize);
            let handle = std::thread::Builder::new()
                .name("instance-show".into())
                .spawn(move || {
                    let handles = [show as HANDLE, stop as HANDLE];
                    loop {
                        // Safety: both handles remain live until Drop signals stop and joins.
                        let status = unsafe {
                            WaitForMultipleObjects(
                                handles.len() as u32,
                                handles.as_ptr(),
                                0,
                                INFINITE,
                            )
                        };
                        if status == WAIT_OBJECT_0 {
                            on_show();
                        } else {
                            break;
                        }
                    }
                });
            if let Ok(handle) = handle {
                self.watcher = Some(handle);
            }
        }
        #[cfg(not(windows))]
        {
            use std::sync::atomic::Ordering;
            let (Some(listener), None) = (self.listener.take(), self.watcher.as_ref()) else {
                return;
            };
            let stopping = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let stop_flag = stopping.clone();
            let handle = std::thread::Builder::new()
                .name("instance-show".into())
                .spawn(move || {
                    for stream in listener.incoming() {
                        if stop_flag.load(Ordering::Acquire) {
                            break;
                        }
                        if stream.is_ok() {
                            on_show();
                        }
                    }
                });
            if let Ok(handle) = handle {
                self.stopping = Some(stopping);
                self.watcher = Some(handle);
            }
        }
    }

    pub fn show_existing() -> std::io::Result<()> {
        #[cfg(windows)]
        {
            Self::signal_named(&Self::mutex_name())
        }
        #[cfg(not(windows))]
        {
            Self::signal_at(&Self::lock_path())
        }
    }

    #[cfg(windows)]
    fn mutex_name() -> String {
        let mut name = if crate::demo() {
            r"Local\TracePlotter-demo"
        } else {
            r"Local\TracePlotter"
        }
        .to_owned();
        if let Some(id) = crate::instance_id() {
            name.push('-');
            name.push_str(&id.to_string());
        }
        name
    }

    #[cfg(windows)]
    fn show_event_name(name: &str) -> Vec<u16> {
        format!("{name}-show").encode_utf16().chain([0]).collect()
    }

    #[cfg(not(windows))]
    fn lock_path() -> std::path::PathBuf {
        crate::data_dir().join("instance.lock")
    }

    #[cfg(windows)]
    fn named(name: &str) -> std::io::Result<Option<Self>> {
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::{CreateEventW, CreateMutexW};
        let mutex_name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // Safety: the name is null-terminated and lives through the call. The returned
        // handle is kept until shutdown, including while the window is hidden.
        let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr()) };
        if mutex.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        // Safety: GetLastError immediately follows the successful CreateMutexW call.
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            // Safety: this launch owns the returned handle, but is not keeping it.
            unsafe { CloseHandle(mutex) };
            return Ok(None);
        }
        let event_name = Self::show_event_name(name);
        // Safety: event_name is null-terminated and lives through the call.
        let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, event_name.as_ptr()) };
        let show_event = (!event.is_null()).then_some(event);
        Ok(Some(Self {
            mutex,
            show_event,
            stop_event: None,
            watcher: None,
        }))
    }

    #[cfg(windows)]
    fn signal_named(name: &str) -> std::io::Result<()> {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};
        use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
        // Best effort: let the running instance take focus while this dialog is foreground.
        // Safety: ASFW_ANY is a documented constant requiring no pointers.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        let event_name = Self::show_event_name(name);
        // Safety: event_name is null-terminated and lives through the call.
        let handle = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, event_name.as_ptr()) };
        if handle.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        // Safety: handle is valid and open with EVENT_MODIFY_STATE.
        let result = if unsafe { SetEvent(handle) } == 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        };
        // Safety: this function owns handle and closes it exactly once.
        unsafe { CloseHandle(handle) };
        result
    }

    #[cfg(not(windows))]
    fn at(path: &std::path::Path) -> std::io::Result<Option<Self>> {
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;
        match lock.try_lock() {
            Ok(()) => {
                let sock_path = path.with_extension("sock");
                let _ = std::fs::remove_file(&sock_path);
                let listener = std::os::unix::net::UnixListener::bind(&sock_path).ok();
                Ok(Some(Self {
                    lock,
                    sock_path,
                    listener,
                    stopping: None,
                    watcher: None,
                }))
            }
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(error)) => Err(error),
        }
    }

    #[cfg(not(windows))]
    fn signal_at(lock_path: &std::path::Path) -> std::io::Result<()> {
        let _ = std::os::unix::net::UnixStream::connect(lock_path.with_extension("sock"))?;
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for Instance {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::SetEvent;
        if let Some(stop) = self.stop_event {
            // Safety: stop is valid and still open until after the watcher joins.
            unsafe { SetEvent(stop) };
        }
        if let Some(watcher) = self.watcher.take() {
            let _ = watcher.join();
        }
        if let Some(stop) = self.stop_event.take() {
            // Safety: watcher has exited, and this guard closes stop exactly once.
            unsafe { CloseHandle(stop) };
        }
        if let Some(show) = self.show_event.take() {
            // Safety: watcher has exited, and this guard closes show exactly once.
            unsafe { CloseHandle(show) };
        }
        // Safety: this guard owns the mutex handle and closes it exactly once.
        unsafe { CloseHandle(self.mutex) };
    }
}

#[cfg(not(windows))]
impl Drop for Instance {
    fn drop(&mut self) {
        use std::sync::atomic::Ordering;
        let woke = self.stopping.take().is_some_and(|stopping| {
            stopping.store(true, Ordering::Release);
            std::os::unix::net::UnixStream::connect(&self.sock_path).is_ok()
        });
        if woke && let Some(watcher) = self.watcher.take() {
            let _ = watcher.join();
        }
        drop(self.listener.take());
        let _ = std::fs::remove_file(&self.sock_path);
        let _ = self.lock.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_launches_are_rejected_until_the_first_instance_exits() {
        #[cfg(windows)]
        let name = format!(r"Local\TracePlotter-test-{}", uuid::Uuid::new_v4());
        #[cfg(windows)]
        let acquire = || Instance::named(&name);
        #[cfg(not(windows))]
        let dir = tempfile::tempdir().unwrap();
        #[cfg(not(windows))]
        let acquire = || Instance::at(&dir.path().join("instance.lock"));

        let first = acquire().unwrap().unwrap();
        assert!(acquire().unwrap().is_none());
        assert!(acquire().unwrap().is_none());
        drop(first);
        assert!(acquire().unwrap().is_some());
    }

    #[test]
    fn show_signal_notifies_the_running_instance_repeatedly() {
        use std::sync::mpsc;
        use std::time::Duration;

        #[cfg(windows)]
        let name = format!(r"Local\TracePlotter-show-test-{}", uuid::Uuid::new_v4());
        #[cfg(windows)]
        let mut first = Instance::named(&name).unwrap().unwrap();
        #[cfg(windows)]
        let signal = || Instance::signal_named(&name);

        #[cfg(not(windows))]
        let dir = tempfile::tempdir().unwrap();
        #[cfg(not(windows))]
        let path = dir.path().join("instance.lock");
        #[cfg(not(windows))]
        let mut first = Instance::at(&path).unwrap().unwrap();
        #[cfg(not(windows))]
        let signal = || Instance::signal_at(&path);

        let (tx, rx) = mpsc::channel();
        first.listen_for_show(move || {
            let _ = tx.send(());
        });
        signal().unwrap();
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        signal().unwrap();
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        drop(first);
    }
}
