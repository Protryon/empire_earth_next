//! A checkpoint position counts advancing batches after the native load.
//! The last batch can be captured, but it has no subsequent input for a resume.
use std::path::Path;

#[derive(Clone, Copy)]
enum Schedule {
    Off,
    Once(usize),
    Every(usize),
}

pub(super) struct Checkpoints {
    schedule: Schedule,
    batches: usize,
    resume: bool,
}

impl Checkpoints {
    pub(super) fn from_env(path: &Path, batches: usize) -> Self {
        let resume = std::env::var_os("EE_SIM_NATIVE_RESUME_PORTABLE").is_some();
        let check = std::env::var_os("EE_SIM_NATIVE_CHECK_PORTABLE").is_some();
        let at = std::env::var_os("EE_SIM_NATIVE_CHECKPOINT_AT");
        let every = std::env::var_os("EE_SIM_NATIVE_CHECKPOINT_EVERY");
        let position = |text: std::ffi::OsString| {
            let n = text.into_string().unwrap().parse::<usize>().expect("native checkpoint position");
            assert!(n > 0 && n <= batches, "checkpoint outside trace for {}", path.display());
            assert!(!resume || n < batches, "no batch after portable resume for {}", path.display());
            n
        };
        let schedule = if let Some(step) = every {
            assert!(at.is_none(), "choose either a single checkpoint or an interval");
            Schedule::Every(position(step))
        } else if resume || check {
            Schedule::Once(position(at.unwrap_or_else(|| "1".into())))
        } else {
            Schedule::Off
        };
        Self { schedule, batches, resume }
    }

    pub(super) fn due(&self, batch: usize) -> bool {
        match self.schedule {
            Schedule::Off => false,
            Schedule::Once(n) => batch == n,
            Schedule::Every(step) => batch == self.batches || batch.is_multiple_of(step),
        }
    }

    pub(super) fn reload_at(&self, batch: usize) -> bool {
        self.resume && batch < self.batches && self.due(batch)
    }

    pub(super) fn report(&self, path: &Path, checked: usize, rejected: usize) {
        let path = path.display();
        match self.schedule {
            Schedule::Off => assert_eq!(checked, 0),
            Schedule::Once(_) => {
                assert_eq!(checked, 1);
                if rejected == 0 {
                    if self.resume {
                        eprintln!("Resumed portable session for {path}");
                    } else {
                        eprintln!("Verified portable capture for {path}");
                    }
                }
            }
            Schedule::Every(step) => {
                assert_eq!(checked, self.batches.div_ceil(step));
                eprintln!("Portable checkpoints for {path} checked {checked}, rejected {rejected}");
                if rejected == 0 {
                    let action = if self.resume { "Resumed" } else { "Checked" };
                    eprintln!("{action} portable sweep every {step} batches for {path}");
                }
            }
        }
    }
}

#[test]
fn the_last_batch_is_checked_once_and_never_resumed() {
    for batches in [8, 9] {
        let plan = Checkpoints { schedule: Schedule::Every(4), batches, resume: true };
        let points = (1..=batches).filter(|&n| plan.due(n)).collect::<Vec<_>>();
        let mut expected = vec![4, 8];
        if batches == 9 {
            expected.push(9);
        }
        assert_eq!(points, expected);
        for n in 1..=batches {
            assert_eq!(plan.reload_at(n), n < batches && expected.contains(&n));
        }
        let single = Checkpoints { schedule: Schedule::Once(4), ..plan };
        assert!(single.reload_at(4));
        assert!(!single.due(8));
        let capture = Checkpoints { resume: false, ..plan };
        assert!(capture.due(4));
        assert!(!capture.reload_at(4));
    }
}
