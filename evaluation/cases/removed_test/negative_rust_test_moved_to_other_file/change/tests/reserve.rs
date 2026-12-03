use shop::{reserve, Stock};

#[test]
fn reserves_the_last_items() {
    let mut stock = Stock { item: "pen".to_owned(), count: 2 };
    reserve(&mut stock, 2).unwrap();
    assert_eq!(stock.count, 0);
}
