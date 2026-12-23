use crate::git::{Change, DiffLine, Repos, Staging, Status};
use anyhow::Result;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

const QUIET_TIME_BEFORE_REFRESH: Duration = Duration::from_millis(100);
const LONGEST_WAIT_FOR_REFRESH: Duration = Duration::from_millis(500);

pub enum Update {
    Status(Result<Vec<Status>>),
    Diff { change: Change, lines: Vec<DiffLine> },
    Message(String),
}

enum Request {
    FilesChanged(Vec<PathBuf>),
    Refresh,
    Diff(Change),
    Edit(Edit),
}

enum Edit {
    ToggleStage(Change),
    Discard(Change),
}

// Runs every git command on its own thread, so keys never wait for git.
pub struct GitWorker {
    requests: Sender<Request>,
    updates: Receiver<Update>,
    _watcher: RecommendedWatcher,
}

impl GitWorker {
    pub fn start(repos: Repos) -> Result<GitWorker> {
        let (requests, requests_rx) = mpsc::channel();
        let (updates_tx, updates) = mpsc::channel();
        let files_changed = requests.clone();
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res {
                let _ = files_changed.send(Request::FilesChanged(event.paths));
            }
        })?;
        for folder in repos.folders_to_watch() {
            watcher.watch(folder, RecursiveMode::Recursive)?;
        }
        std::thread::spawn(move || serve(repos, requests_rx, updates_tx));
        let worker = GitWorker { requests, updates, _watcher: watcher };
        worker.refresh();
        Ok(worker)
    }

    pub fn refresh(&self) {
        let _ = self.requests.send(Request::Refresh);
    }

    pub fn diff(&self, change: &Change) {
        let _ = self.requests.send(Request::Diff(change.clone()));
    }

    pub fn toggle_stage(&self, change: &Change) {
        let _ = self.requests.send(Request::Edit(Edit::ToggleStage(change.clone())));
    }

    pub fn discard(&self, change: &Change) {
        let _ = self.requests.send(Request::Edit(Edit::Discard(change.clone())));
    }

    pub fn updates(&self) -> Vec<Update> {
        self.updates.try_iter().collect()
    }
}

#[derive(Default)]
struct Work {
    changed_paths: Vec<PathBuf>,
    refresh: bool,
    edits: Vec<Edit>,
    latest_diff: Option<Change>,
}

impl Work {
    fn add(&mut self, request: Request) {
        match request {
            Request::FilesChanged(paths) => self.changed_paths.extend(paths),
            Request::Refresh => self.refresh = true,
            Request::Diff(change) => self.latest_diff = Some(change),
            Request::Edit(edit) => self.edits.push(edit),
        }
    }
}

// A steady stream of changes must not hold the refresh back forever.
#[derive(Default)]
struct Burst {
    first: Option<Instant>,
    last: Option<Instant>,
}

impl Burst {
    fn note(&mut self, now: Instant) {
        self.first.get_or_insert(now);
        self.last = Some(now);
    }

    fn refresh_due(&self) -> Option<Instant> {
        Some((self.last? + QUIET_TIME_BEFORE_REFRESH).min(self.first? + LONGEST_WAIT_FOR_REFRESH))
    }
}

fn serve(repos: Repos, requests: Receiver<Request>, updates: Sender<Update>) {
    let mut burst = Burst::default();
    loop {
        let first = match burst.refresh_due() {
            None => match requests.recv() {
                Ok(request) => Some(request),
                Err(_) => return,
            },
            Some(due) => match requests.recv_timeout(due.saturating_duration_since(Instant::now())) {
                Ok(request) => Some(request),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
        };
        // Handle everything queued at once, so only the newest diff request costs a git run.
        let mut work = Work::default();
        for request in first.into_iter().chain(requests.try_iter()) {
            work.add(request);
        }
        let mut sent = Vec::new();
        for edit in &work.edits {
            let (done, change) = match edit {
                Edit::ToggleStage(change) => (
                    repos.toggle_stage(change).map(|staging| match staging {
                        Staging::Staged => "staged",
                        Staging::Unstaged => "unstaged",
                    }),
                    change,
                ),
                Edit::Discard(change) => (repos.discard(change).map(|()| "discarded"), change),
            };
            sent.push(Update::Message(match done {
                Ok(verb) => format!("{verb} {}", change.path_from_root()),
                Err(err) => format!("{err:#}"),
            }));
        }
        if !work.changed_paths.is_empty() && repos.affects_status(&work.changed_paths) {
            burst.note(Instant::now());
        }
        let refresh_due = burst.refresh_due().is_some_and(|due| due <= Instant::now());
        if work.refresh || !work.edits.is_empty() || refresh_due {
            burst = Burst::default();
            sent.push(Update::Status(repos.status()));
        }
        if let Some(change) = work.latest_diff {
            let lines = repos.diff(&change).unwrap_or_else(|err| DiffLine::unmarked(&format!("{err:#}")));
            sent.push(Update::Diff { change, lines });
        }
        for update in sent {
            if updates.send(update).is_err() {
                return;
            }
        }
    }
}
