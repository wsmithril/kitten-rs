macro_rules! assert_persistent_eq {
    ($left:expr, $right:expr $(, $($message:tt)+)?) => {{
        let mut left = $left.clone();
        let mut right = $right.clone();
        // Undo is process-local; this comparison covers the persisted game.
        left.undo = Default::default();
        right.undo = Default::default();
        assert_eq!(left, right $(, $($message)+)?);
    }};
}
