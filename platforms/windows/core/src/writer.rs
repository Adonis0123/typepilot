//! Normal saves and shutdown share the same writer. Acknowledged saves are
//! barriers: an older in-flight snapshot must never replace the final one.
use pilot::State;
use std::{
    io,
    sync::mpsc::{self, Sender},
    thread,
    time::Duration,
};

struct Save {
    state: State,
    done: Option<Sender<bool>>,
}

pub struct Writer(Sender<Save>);

impl Writer {
    pub fn spawn(
        save: impl Fn(&State) -> bool + Send + 'static,
        notify: impl Fn(bool) + Send + 'static,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel::<Save>();
        thread::Builder::new()
            .name("tp-state-writer".into())
            .spawn(move || {
                while let Ok(mut job) = rx.recv() {
                    while job.done.is_none()
                        && let Ok(next) = rx.try_recv()
                    {
                        job = next;
                    }
                    let ok = save(&job.state);
                    if let Some(done) = job.done {
                        let _ = done.send(ok);
                    } else {
                        notify(ok);
                    }
                }
            })?;
        Ok(Self(tx))
    }

    pub fn queue(&self, state: State) -> bool {
        self.0.send(Save { state, done: None }).is_ok()
    }

    pub fn flush(&self, state: State) -> bool {
        let (tx, rx) = mpsc::channel();
        self.0
            .send(Save {
                state,
                done: Some(tx),
            })
            .is_ok()
            && rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pilot::Target;

    fn snapshot(source: &str) -> State {
        let mut data = State::default();
        data.remembered
            .insert("demo.exe".into(), Target::from(source));
        data
    }

    #[test]
    fn a_slow_background_save_finishes_before_the_exit_snapshot() {
        let (started, wait) = mpsc::channel();
        let (resume, go) = mpsc::channel();
        let (record, reads) = mpsc::channel();
        let writer = Writer::spawn(
            move |state| {
                let name = state.remembered["demo.exe"].source.clone();
                if name == "previous" {
                    started.send(()).unwrap();
                    go.recv_timeout(Duration::from_secs(2)).unwrap();
                }
                record.send(name).unwrap();
                true
            },
            |_| {},
        )
        .unwrap();
        assert!(writer.queue(snapshot("previous")));
        wait.recv_timeout(Duration::from_secs(2)).unwrap();
        let shutdown = thread::spawn(move || writer.flush(snapshot("latest")));
        resume.send(()).unwrap();
        assert!(shutdown.join().unwrap());
        assert_eq!(reads.try_iter().collect::<Vec<_>>(), ["previous", "latest"]);
    }

    #[test]
    fn shutdown_reports_storage_failure() {
        let writer = Writer::spawn(|_| false, |_| {}).unwrap();
        assert!(!writer.flush(State::default()));
    }
}
