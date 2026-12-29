use std::marker::PhantomData;

use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};

/// Keeps COM initialised on the current thread. Not `Send`, because COM init is per thread.
pub struct ComGuard(PhantomData<*const ()>);

impl ComGuard {
    pub fn sta() -> windows::core::Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()? };
        Ok(Self(PhantomData))
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

/// Runs `f` on a fresh single-threaded-apartment thread and waits for the result.
pub fn run_sta<T: Send + 'static>(
    f: impl FnOnce() -> crate::error::Result<T> + Send + 'static,
) -> crate::error::Result<T> {
    std::thread::Builder::new()
        .name("wpm-sta".into())
        .spawn(move || {
            let _com = ComGuard::sta()?;
            f()
        })?
        .join()
        .unwrap_or_else(|_| Err(crate::error::Error::msg("A Windows worker thread crashed")))
}
