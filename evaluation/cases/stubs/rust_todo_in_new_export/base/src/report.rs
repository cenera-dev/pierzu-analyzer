pub struct Row {
    pub name: String,
    pub amount: u64,
}

pub fn total(rows: &[Row]) -> u64 {
    rows.iter().map(|row| row.amount).sum()
}
