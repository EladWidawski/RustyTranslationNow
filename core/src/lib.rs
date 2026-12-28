//! RustyTranslationNow without its window: sound, engines, settings and checks.
pub mod audio;
pub mod check;
pub mod clipboard;
pub mod dsp;
pub mod engine;
pub mod fulltest;
pub mod hearing;
pub mod hotkeys;
pub mod hybrid;
pub mod lang;
pub mod local;
pub mod pipeline;
pub mod rename;
pub mod settings;
pub mod support;
pub mod transcript;
pub mod virtual_mic;
pub mod voice;

/// Runs `work` to its end from ordinary code. Window commands already run inside a runtime, where
/// `block_on` panics and the window would wait for its answer forever, so this uses its own thread.
pub fn wait<T: Send>(runtime: &tokio::runtime::Handle, work: impl std::future::Future<Output = T> + Send) -> T {
    std::thread::scope(|s| s.spawn(|| runtime.block_on(work)).join())
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn waiting_works_inside_a_window_command() {
        let own = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        assert_eq!(crate::wait(own.handle(), async { tokio::time::sleep(std::time::Duration::from_millis(5)).await; 7 }), 7);
        own.shutdown_background();
    }
}
