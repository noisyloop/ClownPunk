//! The proof behind your best score: which replay is kept, and whether it passes.
//!
//! The answer is never stored. A line saying "verified=1" could simply be typed in,
//! so the kept replay is played again every time the game starts, in the background.
//! Nothing here blames or punishes anyone: without a proof there is just no label.
use crate::replay::{self, Replay, Verdict};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

pub struct Proof {
    /// The kept replay. A new one waits next to it until it has passed.
    kept: PathBuf,
    best: Option<u32>,
    checking: Option<Receiver<Option<u32>>>,
    /// The best run that ended while another was being checked.
    waiting: Option<Replay>,
}

impl Proof {
    /// `kept` is where the best replay lives. Starts checking what's there.
    pub fn new(kept: PathBuf) -> Proof {
        let mut p = Proof { kept, best: None, checking: None, waiting: None };
        if p.kept.exists() || candidate(&p.kept).exists() {
            p.check();
        }
        p
    }

    fn check(&mut self) {
        let (tell, hear) = channel();
        let kept = self.kept.clone();
        let started = std::thread::Builder::new().name("replay check".into()).spawn(move || {
            let _ = tell.send(settle(&kept));
        });
        self.checking = started.is_ok().then_some(hear);
    }

    /// A run ended. Keep its replay if it beats the best one.
    pub fn offer(&mut self, r: Replay) {
        if r.score > self.waiting.as_ref().map_or(0, |w| w.score) {
            self.waiting = Some(r);
        }
    }

    /// Call every frame. Returns the best score whose replay passed.
    pub fn poll(&mut self) -> Option<u32> {
        if let Some(c) = &self.checking {
            match c.try_recv() {
                Ok(best) => (self.best, self.checking) = (best, None),
                Err(TryRecvError::Disconnected) => self.checking = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.checking.is_none() && self.write_waiting() {
            self.check();
        }
        self.best
    }

    /// The game is closing. An unchecked run is checked at the next start.
    pub fn close(&mut self) {
        self.write_waiting();
    }

    fn write_waiting(&mut self) -> bool {
        match self.waiting.take() {
            Some(r) if r.score > self.best.unwrap_or(0) => crate::save::write_whole(&candidate(&self.kept), &replay::encode(&r)),
            _ => false,
        }
    }
}

fn candidate(kept: &Path) -> PathBuf {
    let mut p = kept.as_os_str().to_owned();
    p.push(".new");
    PathBuf::from(p)
}

fn score_of(path: &Path) -> Option<u32> {
    match replay::verify(&replay::read(path).ok()?) {
        Verdict::Verified(r) => Some(r.score),
        _ => None,
    }
}

/// Play the kept replay and the new one, and keep the better of those that pass.
fn settle(kept: &Path) -> Option<u32> {
    let new = candidate(kept);
    let (old_score, new_score) = (score_of(kept), score_of(&new));
    if new_score > old_score && std::fs::rename(&new, kept).is_ok() {
        return new_score;
    }
    let _ = std::fs::remove_file(&new);
    old_score
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::record::robot::Robot;

    fn wait(p: &mut Proof) -> Option<u32> {
        for _ in 0..3000 {
            p.poll();
            if p.checking.is_none() && p.waiting.is_none() {
                return p.best;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("never finished");
    }

    #[test]
    fn only_a_replay_that_passes_gets_the_label() {
        let dir = std::env::temp_dir().join(format!("clownpunk-proof-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let kept = dir.join("save.best.replay");
        let (low, high) = (Robot::recording(4, 1500), Robot::recording(4, 3000));
        assert!(0 < low.score && low.score < high.score);

        let mut p = Proof::new(kept.clone());
        assert_eq!(wait(&mut p), None, "nothing to show for a new player or an old save");
        p.offer(low.clone());
        assert_eq!(wait(&mut p), Some(low.score));
        p.offer(Replay { score: 999_999, ..low.clone() });
        assert_eq!(wait(&mut p), Some(low.score), "a forged one changes nothing");
        p.offer(high.clone());
        assert_eq!(wait(&mut p), Some(high.score));
        p.offer(low.clone());
        assert_eq!(wait(&mut p), Some(high.score), "a worse run doesn't replace it");
        assert_eq!(wait(&mut Proof::new(kept.clone())), Some(high.score), "checked again at the next start");

        // Closing the game right after a run: checked next time.
        std::fs::remove_file(&kept).unwrap();
        let mut p = Proof::new(kept.clone());
        p.offer(low.clone());
        p.close();
        assert_eq!(wait(&mut Proof::new(kept.clone())), Some(low.score));

        // Swapped for a forged file: no label, and the file is left alone.
        let forged = replay::encode(&Replay { score: 999_999, ..low });
        std::fs::write(&kept, &forged).unwrap();
        assert_eq!(wait(&mut Proof::new(kept.clone())), None);
        assert_eq!(std::fs::read(&kept).unwrap(), forged);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
