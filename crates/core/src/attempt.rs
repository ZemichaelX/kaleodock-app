//! Trying once more. Windows sometimes refuses a thing the first time and
//! grants it a moment later (a web view, while another copy's is still
//! shutting down: "Server execution failed"). One more try, after a wait,
//! and then the answer stands: more would only hide a real fault.

/// Runs `make`. If it fails, `wait` is called with the error (to log it,
/// clear up, and let a moment pass) and `make` runs once more; what that
/// second try gives is the answer.
///
/// # Errors
/// What `make` failed with the second time.
pub fn twice<T, E>(mut make: impl FnMut() -> Result<T, E>, wait: impl FnOnce(&E)) -> Result<T, E> {
    make().or_else(|first| {
        wait(&first);
        make()
    })
}

#[cfg(test)]
mod tests {
    use super::twice;

    #[test]
    fn what_works_the_first_time_is_not_tried_again() {
        let mut tries = 0;
        let mut waits = 0;
        let made: Result<u32, &str> = twice(
            || {
                tries += 1;
                Ok(7)
            },
            |_| waits += 1,
        );
        assert_eq!(made, Ok(7));
        assert_eq!((tries, waits), (1, 0));
    }

    #[test]
    fn what_fails_once_is_tried_once_more_after_the_wait() {
        let mut tries = 0;
        let mut waited_for = None;
        let made: Result<u32, &str> = twice(
            || {
                tries += 1;
                if tries == 1 {
                    Err("Server execution failed")
                } else {
                    Ok(7)
                }
            },
            |err| waited_for = Some(*err),
        );
        assert_eq!(made, Ok(7));
        assert_eq!(tries, 2);
        assert_eq!(waited_for, Some("Server execution failed"));
    }

    #[test]
    fn what_fails_twice_fails_with_the_second_error_and_is_not_tried_a_third_time() {
        let mut tries = 0;
        let mut waits = 0;
        let made: Result<u32, String> = twice(
            || {
                tries += 1;
                Err(format!("refused, try {tries}"))
            },
            |_| waits += 1,
        );
        assert_eq!(made, Err("refused, try 2".to_owned()));
        assert_eq!((tries, waits), (2, 1));
    }
}
