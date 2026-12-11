use pretty_assertions::assert_eq;
use sigmaos_tty::tty_name;

#[test]
fn not_a_tty_in_test() {
    // Tests run without a controlling terminal on stdin.
    assert_eq!(tty_name(), None);
}
