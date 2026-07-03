use super::*;

#[test]
fn ids_are_unique() {
    let a = new_id("t");
    let b = new_id("t");
    assert_ne!(a, b);
    assert!(a.starts_with("t_"));
}
