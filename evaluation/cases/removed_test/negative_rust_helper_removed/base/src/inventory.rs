pub struct Stock {
    pub item: String,
    pub count: u32,
}

pub fn reserve(stock: &mut Stock, wanted: u32) -> Result<(), String> {
    if wanted > stock.count {
        return Err(format!("only {} of {} left", stock.count, stock.item));
    }
    stock.count -= wanted;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pens(count: u32) -> Stock {
        Stock { item: "pen".to_owned(), count }
    }

    fn cups(count: u32) -> Stock {
        Stock { item: "cup".to_owned(), count }
    }

    #[test]
    fn reserves_available_items() {
        let mut stock = pens(3);
        reserve(&mut stock, 2).unwrap();
        assert_eq!(stock.count, 1);
    }
}
