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
