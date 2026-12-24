pub fn greeting() -> &'static str {
    "你好！"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greets_in_chinese() {
        assert_eq!(greeting(), "broken");
    }
}
