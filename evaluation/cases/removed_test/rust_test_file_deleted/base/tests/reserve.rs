use shop::{reserve, Stock};

#[test]
fn reserves_from_outside_the_crate() {
    let mut stock = Stock { item: "cup".to_owned(), count: 4 };
    reserve(&mut stock, 4).unwrap();
    assert_eq!(stock.count, 0);
}
