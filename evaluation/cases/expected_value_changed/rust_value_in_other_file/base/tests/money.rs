use money::round_cents;

#[test]
fn rounds_half_up() {
    assert_eq!(round_cents(1.005), 101);
    assert_eq!(round_cents(2.5), 250);
}
