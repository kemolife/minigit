//! Command-line argument parsing. Pure — no I/O — so the argument grammar is
//! unit-testable without spawning the binary.

#[derive(Debug, PartialEq)]
pub enum Command {
    Init,
    Status,
    Commit(String),
    Checkout(String),
    Log,
    Gc,
}

/// Parse `std::env::args()`-style tokens (arg 0 is the program name).
pub fn parse(args: &[String]) -> Result<Command, String> {
    match args.get(1).map(String::as_str) {
        Some("init") => Ok(Command::Init),
        Some("status") => Ok(Command::Status),
        Some("commit") => match (args.get(2).map(String::as_str), args.get(3)) {
            (Some("-m"), Some(m)) => Ok(Command::Commit(m.clone())),
            _ => Err("usage: commit -m <message>".to_string()),
        },
        Some("checkout") => match args.get(2).map(String::as_str) {
            Some(commit_hash) => Ok(Command::Checkout(commit_hash.to_string())),
            _ => Err("usage: checkout <commit-hash>".to_string()),
        },
        Some("log") => Ok(Command::Log),
        Some("gc") => Ok(Command::Gc),
        _ => Err("usage: minigit <init|status|commit|checkout|log|gc>".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(tokens: &[&str]) -> Vec<String> {
        std::iter::once("minigit")
            .chain(tokens.iter().copied())
            .map(String::from)
            .collect()
    }

    #[test]
    fn parses_simple_commands() {
        assert_eq!(parse(&args(&["init"])), Ok(Command::Init));
        assert_eq!(parse(&args(&["status"])), Ok(Command::Status));
        assert_eq!(parse(&args(&["log"])), Ok(Command::Log));
        assert_eq!(parse(&args(&["gc"])), Ok(Command::Gc));
    }

    #[test]
    fn parses_commit_with_message() {
        assert_eq!(
            parse(&args(&["commit", "-m", "hello"])),
            Ok(Command::Commit("hello".to_string()))
        );
    }

    #[test]
    fn parses_checkout_hash() {
        assert_eq!(
            parse(&args(&["checkout", "abc123"])),
            Ok(Command::Checkout("abc123".to_string()))
        );
    }

    #[test]
    fn commit_without_message_errors() {
        assert!(parse(&args(&["commit"])).is_err());
        assert!(parse(&args(&["commit", "-m"])).is_err());
    }

    #[test]
    fn checkout_without_hash_errors() {
        assert!(parse(&args(&["checkout"])).is_err());
    }

    #[test]
    fn unknown_and_missing_commands_error() {
        assert!(parse(&args(&["frobnicate"])).is_err());
        assert!(parse(&args(&[])).is_err());
    }
}
