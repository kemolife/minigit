use std::path::Path;

mod repo;
mod init;
mod status;
mod commit;
mod checkout;
mod log;

enum Comand {
    Init,
    Status,
    Commit(String),
    Checkout(String),
    Log,
}

fn parse(args: &[String]) -> Result<Comand, String> {
    match args.get(1).map(String::as_str) {
        Some("init") => Ok(Comand::Init),
        Some("status") => Ok(Comand::Status),
        Some("commit") => match (args.get(2).map(String::as_str), args.get(3)) {
            (Some("-m"), Some(m)) => Ok(Comand::Commit(m.clone())),
            _ => Err("usage: commit -m <message>".to_string()),
        },
        Some("checkout") => match args.get(2).map(String::as_str) {
            Some(commit_hash) => Ok(Comand::Checkout(commit_hash.to_string())),
            _ => Err("test".to_string()),
        },
        Some("log") => Ok(Comand::Log),
        _ =>  Err("usage: minigit <init|status|commit|checkout|log>".to_string()),
    }
} 

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let current_dir = Path::new(".");
    match parse(&args) {
        Ok(Comand::Init) => match init::init(current_dir) {
            Ok(()) => println!("Initialized repository"),
            Err(e) => eprintln!("Error: {e}"),
        },
        Ok(Comand::Status) => match status::status(current_dir) {
            Ok(changes) if changes.is_empty() => println!("Nothing changed"),
            Ok(changes) => {
                for s in changes {
                    println!("{:?}: {}", s.state, s.path.display());
                }
            }
            Err(e) => eprintln!("Error: {e}"),
        },
        Ok(Comand::Commit(msg)) => match commit::apply(current_dir, &msg) {
            Ok(()) => println!("Commited: {msg}"),
            Err(e) => eprint!("Error: {e}"),
        },
        Ok(Comand::Checkout(hash)) => match checkout::checkout(current_dir, &hash) {
            Ok(hash) => println!("Move to previous version, {hash}"),
            Err(e) => eprint!("Error: {e}"),
        },
        Ok(Comand::Log) => match log::log(current_dir) {
            Ok(log) => println!("{log}"),
            Err(e) => eprint!("Error: {e}"),
        },
        Err(msg) => eprintln!("{msg}"),
    }
}
