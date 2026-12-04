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

pub fn evaluate(tokens: &[Token]) -> i64 {
    let mut result = 0;
    let mut adding = true;
    for token in tokens {
        match token {
            Token::Number(value) if adding => result += value,
            Token::Number(_) => unimplemented!("subtraction"),
            Token::Plus => adding = true,
            Token::Minus => adding = false,
        }
    }
    result
}
