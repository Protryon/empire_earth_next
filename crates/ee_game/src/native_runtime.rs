//! Menu and lobby randomness follows the target CRT sequence independently
//! of the simulation generator and any foreign library's use of rand.
pub(crate) use ee_game_platform::locale::set_startup_locale;

pub(crate) fn seed_ui_random_from_clock() {
    stream::seed(ee_base::time::current_time());
}
pub(crate) fn ui_random() -> u32 {
    stream::draw()
}

#[cfg(windows)]
mod stream {
    thread_local! { static STATE: std::cell::Cell<u32> = const { std::cell::Cell::new(1) }; }
    pub fn seed(value: u32) {
        STATE.set(value)
    }
    pub fn draw() -> u32 {
        let next = STATE.get().wrapping_mul(214013).wrapping_add(2531011);
        STATE.set(next);
        (next >> 16) & 0x7fff
    }
}

#[cfg(all(unix, target_env = "gnu"))]
mod stream {
    use std::sync::{LazyLock, Mutex};
    static STATE: LazyLock<Mutex<Stream>> = LazyLock::new(|| Mutex::new(Stream::new(1)));
    struct Stream {
        words: [u32; 31],
        cursor: usize,
    }
    impl Stream {
        fn new(seed: u32) -> Self {
            let mut words = [0; 31];
            words[0] = seed.max(1);
            let mut value = words[0] as i32 as i64;
            for word in &mut words[1..] {
                value = (value * 16807).rem_euclid(2147483647);
                *word = value as u32;
            }
            let mut stream = Self { words, cursor: 0 };
            // glibc initializes its additive generator with ten full cycles.
            for _ in 0..310 {
                stream.draw();
            }
            stream
        }
        fn draw(&mut self) -> u32 {
            let front = (self.cursor + 3) % 31;
            self.words[front] = self.words[front].wrapping_add(self.words[self.cursor]);
            self.cursor = (self.cursor + 1) % 31;
            self.words[front] >> 1
        }
    }
    #[test]
    fn long_sequences_match_glibc_including_unsigned_seeds() {
        // Fold 4096 libc rand outputs per seed, using wrapping unsigned arithmetic.
        for (seed, expected) in [
            (0, 4701290630821259734),
            (1, 4701290630821259734),
            (1234, 17547617850003945907),
            (1 << 31, 367362935562827789),
            (u32::MAX, 381051009427074397),
        ] {
            let mut stream = Stream::new(seed);
            let result =
                (0..4096).fold(0u64, |hash, _| hash.wrapping_mul(1000003).wrapping_add(u64::from(stream.draw())));
            assert_eq!(result, expected, "seed {seed}");
        }
    }
    pub fn seed(seed: u32) {
        *STATE.lock().unwrap() = Stream::new(seed)
    }
    pub fn draw() -> u32 {
        STATE.lock().unwrap().draw()
    }
}

#[cfg(all(unix, not(target_env = "gnu")))]
mod stream {
    use std::sync::Mutex;
    static STATE: Mutex<u64> = Mutex::new(1);
    pub fn seed(value: u32) {
        *STATE.lock().unwrap() = u64::from(value);
    }
    #[cfg(target_env = "musl")]
    pub fn draw() -> u32 {
        let mut state = STATE.lock().unwrap();
        let next = state.wrapping_sub(1).wrapping_mul(6364136223846793005).wrapping_add(1);
        *state = next.wrapping_add(1);
        (next >> 33) as u32
    }
    #[cfg(not(target_env = "musl"))]
    pub fn draw() -> u32 {
        let mut state = STATE.lock().unwrap();
        if *state == 0 {
            *state = 123459876;
        }
        *state = (*state * 16807) % 2147483647;
        *state as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ui_random_replays_the_native_sequence_in_a_child() {
        // Run locale and sequence checks in an isolated process.
        const CHILD: &str = "EE_GAME_NATIVE_RUNTIME_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["ui_random_replays_the_native_sequence_in_a_child", "--nocapture"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains("native draws checked"));
            return;
        }

        set_startup_locale(b"C\0ignored");
        let draws = || {
            seed_ui_random_from_clock();
            std::array::from_fn::<_, 4, _>(|_| ui_random())
        };
        ee_base::time::pin_time(Some(1234));
        let sequence = draws();
        assert_eq!(draws(), sequence);
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        assert_eq!(sequence, [479142414, 465566339, 961126155, 1057886067]);
        #[cfg(windows)]
        assert_eq!(sequence, [4068, 213, 12761, 8758]);
        ee_base::time::pin_time(Some(1));
        assert_ne!(draws(), sequence);
        ee_base::time::pin_time(None);
        println!("native draws checked");
    }
}
