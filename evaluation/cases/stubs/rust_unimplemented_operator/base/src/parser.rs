#[derive(Debug, PartialEq)]
pub enum Token {
    Number(i64),
    Plus,
    Minus,
}

pub fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    for word in input.split_whitespace() {
        match word {
            "+" => tokens.push(Token::Plus),
            "-" => tokens.push(Token::Minus),
            number => tokens.push(Token::Number(number.parse().unwrap_or(0))),
        }
    }
    tokens
}
