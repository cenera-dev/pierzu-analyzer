pub struct User {
    pub first_name: String,
    pub last_name: String,
}

impl User {
    pub fn first_name(&self) -> &str {
        &self.first_name
    }

    pub fn last_name(&self) -> &str {
        &self.last_name
    }
}
