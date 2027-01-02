//! Saves the code a moment after the student stops typing, one save at a time.

use std::time::Duration;

use gpui_kit::{Context, SharedString, Task};
use tokio::sync::oneshot;

pub const DELAY: Duration = Duration::from_millis(600);

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SaveStatus {
    Saved,
    Pending,
    Saving,
    Error(SharedString),
}

type Save = Box<dyn Fn(String, &mut Context<Autosave>) -> Task<Result<(), SharedString>>>;

pub struct Autosave {
    save: Save,
    status: SaveStatus,
    /// Code that no save has taken yet, or whose save failed.
    pending: Option<String>,
    /// Code being saved now.
    saving: Option<String>,
    timer: Option<Task<()>>,
    /// Who waits for the save in progress.
    waiting: Vec<oneshot::Sender<()>>,
}

impl Autosave {
    pub fn new(
        save: impl Fn(String, &mut Context<Self>) -> Task<Result<(), SharedString>> + 'static,
    ) -> Self {
        Self {
            save: Box::new(save),
            status: SaveStatus::Saved,
            pending: None,
            saving: None,
            timer: None,
            waiting: Vec::new(),
        }
    }

    pub fn status(&self) -> &SaveStatus {
        &self.status
    }

    /// The last code, when it has not reached its file.
    pub fn unsaved(&self) -> Option<&str> {
        self.pending.as_deref().or(self.saving.as_deref())
    }

    pub fn schedule(&mut self, code: String, cx: &mut Context<Self>) {
        self.pending = Some(code);
        self.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DELAY).await;
            _ = this.update(cx, |this, cx| {
                this.timer = None;
                this.save_next(cx);
            });
        }));
        self.set(SaveStatus::Pending, cx);
    }

    /// Saves now whatever is not saved. False when it could not be: that code
    /// must not be dropped.
    pub fn flush(&mut self, cx: &mut Context<Self>) -> Task<bool> {
        self.timer = None;
        self.save_next(cx);
        cx.spawn(async move |this, cx| {
            loop {
                let wait = this.update(cx, |this, cx| {
                    // Typed while waiting: its own timer would be too late.
                    if this.saving.is_none() && this.status == SaveStatus::Pending {
                        this.timer = None;
                        this.save_next(cx);
                    }
                    this.saving.as_ref()?;
                    let (done, wait) = oneshot::channel();
                    this.waiting.push(done);
                    Some(wait)
                });
                match wait {
                    Ok(Some(wait)) => _ = wait.await,
                    Ok(None) => break,
                    Err(_) => return false,
                }
            }
            this.update(cx, |this, _| this.status == SaveStatus::Saved)
                .unwrap_or(false)
        })
    }

    fn set(&mut self, status: SaveStatus, cx: &mut Context<Self>) {
        self.status = status;
        cx.notify();
    }

    /// Keeps going while newer code is waiting, unless a timer is running: it
    /// starts the next save.
    fn save_next(&mut self, cx: &mut Context<Self>) {
        if self.saving.is_some() || self.timer.is_some() {
            return;
        }
        let Some(code) = self.pending.take() else {
            return;
        };
        self.saving = Some(code.clone());
        self.set(SaveStatus::Saving, cx);
        let saving = (self.save)(code, cx);
        cx.spawn(async move |this, cx| {
            let result = saving.await;
            _ = this.update(cx, |this, cx| {
                let code = this.saving.take();
                let status = match result {
                    Ok(()) if this.pending.is_none() => SaveStatus::Saved,
                    Ok(()) => SaveStatus::Pending,
                    Err(error) => {
                        this.pending = this.pending.take().or(code);
                        SaveStatus::Error(error)
                    }
                };
                let failed = matches!(status, SaveStatus::Error(_));
                this.set(status, cx);
                if !failed {
                    this.save_next(cx);
                }
                for waiting in this.waiting.drain(..) {
                    _ = waiting.send(());
                }
            });
        })
        // The code must reach its file even if nobody is looking.
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{Autosave, SaveStatus, DELAY};
    use gpui_kit::{AppContext as _, Entity, SharedString, Task, TestAppContext};
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;
    use tokio::sync::oneshot;

    type Answer = Result<(), SharedString>;

    /// The saves asked for, and who answers each one.
    type Saves = Rc<RefCell<Vec<(String, Option<oneshot::Sender<Answer>>)>>>;

    fn autosave(cx: &mut TestAppContext) -> (Entity<Autosave>, Saves) {
        let saves = Saves::default();
        let asked = saves.clone();
        let autosave = cx.new(|_| {
            Autosave::new(move |code, cx| {
                let (answer, wait) = oneshot::channel();
                asked.borrow_mut().push((code, Some(answer)));
                cx.spawn(async move |_, _| wait.await.unwrap_or(Ok(())))
            })
        });
        (autosave, saves)
    }

    fn codes(saves: &Saves) -> Vec<String> {
        saves.borrow().iter().map(|save| save.0.clone()).collect()
    }

    fn answer(saves: &Saves, save: usize, answer: Answer, cx: &mut TestAppContext) {
        let sender = saves.borrow_mut()[save].1.take().unwrap();
        sender.send(answer).unwrap();
        cx.run_until_parked();
    }

    fn schedule(autosave: &Entity<Autosave>, code: &str, cx: &mut TestAppContext) {
        autosave.update(cx, |a, cx| a.schedule(code.into(), cx));
    }

    fn wait(time: Duration, cx: &mut TestAppContext) {
        cx.executor().advance_clock(time);
        cx.run_until_parked();
    }

    fn status(autosave: &Entity<Autosave>, cx: &mut TestAppContext) -> SaveStatus {
        autosave.read_with(cx, |a, _| a.status().clone())
    }

    fn flush(autosave: &Entity<Autosave>, cx: &mut TestAppContext) -> Task<bool> {
        let flushing = autosave.update(cx, |a, cx| a.flush(cx));
        cx.run_until_parked();
        flushing
    }

    #[gpui_kit::test]
    async fn debounces_to_one_save_with_the_latest_code(cx: &mut TestAppContext) {
        let (autosave, saves) = autosave(cx);
        schedule(&autosave, "a", cx);
        wait(DELAY / 2, cx);
        schedule(&autosave, "ab", cx);
        wait(DELAY / 2, cx);
        assert!(codes(&saves).is_empty());
        schedule(&autosave, "abc", cx);
        assert_eq!(status(&autosave, cx), SaveStatus::Pending);
        wait(DELAY, cx);
        assert_eq!(codes(&saves), ["abc"]);
        assert_eq!(status(&autosave, cx), SaveStatus::Saving);
        answer(&saves, 0, Ok(()), cx);
        assert_eq!(status(&autosave, cx), SaveStatus::Saved);
    }

    #[gpui_kit::test]
    async fn flush_saves_pending_code_immediately_and_once(cx: &mut TestAppContext) {
        let (autosave, saves) = autosave(cx);
        schedule(&autosave, "x", cx);
        let flushing = flush(&autosave, cx);
        assert_eq!(codes(&saves), ["x"]);
        answer(&saves, 0, Ok(()), cx);
        assert!(flushing.await);
        wait(DELAY * 2, cx);
        assert_eq!(codes(&saves).len(), 1);
    }

    #[gpui_kit::test]
    async fn flush_without_changes_does_not_save(cx: &mut TestAppContext) {
        let (autosave, saves) = autosave(cx);
        assert!(flush(&autosave, cx).await);
        assert!(codes(&saves).is_empty());
    }

    #[gpui_kit::test]
    async fn a_failed_save_keeps_the_code_and_is_tried_again_on_flush(cx: &mut TestAppContext) {
        let (autosave, saves) = autosave(cx);
        schedule(&autosave, "x", cx);
        wait(DELAY, cx);
        answer(&saves, 0, Err("disk full".into()), cx);
        assert_eq!(status(&autosave, cx), SaveStatus::Error("disk full".into()));
        let unsaved = autosave.read_with(cx, |a, _| a.unsaved().map(String::from));
        assert_eq!(unsaved.as_deref(), Some("x"));

        let flushing = flush(&autosave, cx);
        answer(&saves, 1, Err("disk full".into()), cx);
        assert!(!flushing.await, "still failing");

        let flushing = flush(&autosave, cx);
        answer(&saves, 2, Ok(()), cx);
        assert!(flushing.await);
        assert_eq!(codes(&saves), ["x", "x", "x"]);
        assert!(autosave.read_with(cx, |a, _| a.unsaved().is_none()));
    }

    #[gpui_kit::test]
    async fn saves_never_overlap(cx: &mut TestAppContext) {
        let (autosave, saves) = autosave(cx);
        schedule(&autosave, "one", cx);
        wait(DELAY, cx);
        schedule(&autosave, "two", cx);
        wait(DELAY, cx);
        assert_eq!(codes(&saves), ["one"]);
        answer(&saves, 0, Ok(()), cx);
        assert_eq!(codes(&saves), ["one", "two"]);
        answer(&saves, 1, Ok(()), cx);
        assert_eq!(status(&autosave, cx), SaveStatus::Saved);
    }

    #[gpui_kit::test]
    async fn flush_waits_for_the_save_in_progress_and_the_newer_code(cx: &mut TestAppContext) {
        let (autosave, saves) = autosave(cx);
        schedule(&autosave, "one", cx);
        wait(DELAY, cx);
        schedule(&autosave, "two", cx);
        let flushing = flush(&autosave, cx);
        answer(&saves, 0, Ok(()), cx);
        assert_eq!(codes(&saves), ["one", "two"]);
        assert!(!flushing.is_ready());
        answer(&saves, 1, Ok(()), cx);
        assert!(flushing.await);
    }

    #[gpui_kit::test]
    async fn dropping_it_does_not_lose_the_save_in_progress(cx: &mut TestAppContext) {
        let (autosave, saves) = autosave(cx);
        schedule(&autosave, "x", cx);
        let flushing = flush(&autosave, cx);
        drop((flushing, autosave));
        assert_eq!(codes(&saves), ["x"]);
    }
}
