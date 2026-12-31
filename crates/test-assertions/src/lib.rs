//! 失敗メッセージを固定したテスト専用の比較。両辺を左から一度ずつ借りる。
//! 比較する値に Debug を要求せず、式や比較結果の中身を panic に渡さない。

/// `assert_eq!` と同じ比較を行い、失敗時には値を表示しない。
#[macro_export]
macro_rules! assert_eq_redacted {
  ($left:expr, $right:expr $(,)?) => {{
    match (&$left, &$right) {
      (left, right) => {
        ::core::assert!(
          *left == *right,
          "expected equal values"
        );
      }
    }
  }};
}

/// `assert_ne!` と同じ比較を行い、失敗時には値を表示しない。
#[macro_export]
macro_rules! assert_ne_redacted {
  ($left:expr, $right:expr $(,)?) => {{
    match (&$left, &$right) {
      (left, right) => {
        ::core::assert!(
          !(*left == *right),
          "expected different values"
        );
      }
    }
  }};
}
