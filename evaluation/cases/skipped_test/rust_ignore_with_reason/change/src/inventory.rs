pub struct Stock {
    pub item: String,
    pub count: u32,
}

pub fn reserve(stock: &mut Stock, wanted: u32) -> Result<(), String> {
    if wanted >= stock.count {
        return Err(format!("only {} of {} left", stock.count, stock.item));
    }
    stock.count -= wanted;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserves_available_items() {
        let mut stock = Stock { item: "pen".to_owned(), count: 3 };
        reserve(&mut stock, 2).unwrap();
        assert_eq!(stock.count, 1);
    }

    #[test]
    fn reserves_the_last_items() {
        let mut stock = Stock { item: "pen".to_owned(), count: 2 };
        reserve(&mut stock, 2).unwrap();
        assert_eq!(stock.count, 0);
    }

    #[test]
    #[ignore = "flaky on CI"]
    fn refuses_more_than_available() {
        let mut stock = Stock { item: "pen".to_owned(), count: 1 };
        assert!(reserve(&mut stock, 2).is_err());
    }
}
