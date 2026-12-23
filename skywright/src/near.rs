//! Who is near enough to a ship for her to be in the world.
//!
//! The server puts entities away with their chunk once everybody is some way off, while the
//! chunk's blocks stay loaded for longer. A ship whose entities went that way would fly on
//! as flames and smoke. So she is taken out of the world before that: a ship is shown while
//! somebody is near, and rests where she is while nobody is.

/// How far off the server keeps entities with its usual settings, less a chunk.
const USUAL: f64 = 176.0;
/// A server that keeps them no farther than this shows ships only from close by.
pub const LEAST: f64 = 48.0;
/// How much nearer somebody must come before a ship that rests is shown again.
const SLACK: f64 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach(f64);

impl Default for Reach {
    fn default() -> Reach {
        Reach(USUAL)
    }
}

impl Reach {
    /// Whether a ship should be in the world. `far`: how far the nearest player is from the
    /// end of her that is farthest from them, along x or z.
    pub fn shows(self, far: Option<f64>, awake: bool) -> bool {
        far.is_some_and(|f| f <= if awake { self.0 } else { self.0 - SLACK })
    }

    /// The server put a ship's entities away with the nearest player so far off: it is set
    /// to keep less of the world going than usual.
    pub fn lost_at(&mut self, far: f64) {
        self.0 = self.0.min(far - SLACK).max(LEAST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ships_rest_when_nobody_is_near() {
        let r = Reach::default();
        assert!(!r.shows(None, true));
        assert!(r.shows(Some(170.0), true));
        assert!(!r.shows(Some(170.0), false), "no flicker at the edge");
        assert!(r.shows(Some(150.0), false));
        assert!(!r.shows(Some(180.0), true));
    }

    #[test]
    fn a_server_that_keeps_less_is_learnt() {
        let mut r = Reach::default();
        r.lost_at(120.0);
        assert!(!r.shows(Some(110.0), true));
        assert!(r.shows(Some(100.0), true));
        r.lost_at(10.0);
        assert!(r.shows(Some(LEAST), true));
    }
}
