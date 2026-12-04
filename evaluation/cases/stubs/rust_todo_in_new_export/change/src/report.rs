pub struct Row {
    pub name: String,
    pub amount: u64,
}

pub fn total(rows: &[Row]) -> u64 {
    rows.iter().map(|row| row.amount).sum()
}

pub fn export_csv(rows: &[Row]) -> String {
    let header = String::from("name,amount\n");
    if rows.is_empty() {
        return header;
    }
    todo!("write one line per row")
}
