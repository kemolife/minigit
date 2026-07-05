use std::path::Path;

use minigit::cli::{Command, parse};
use minigit::{Repo, checkout, commit, init, log, status};

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let current_dir = Path::new(".");
    match parse(&args)? {
        Command::Init => {
            init::init(current_dir)?;
            println!("Initialized repository");
        }
        Command::Status => {
            let changes = status::status(current_dir)?;
            if changes.is_empty() {
                println!("Nothing changed")
            } else {
                for s in changes {
                    println!("{:?}: {}", s.state, s.path.display());
                }
            }
        }
        Command::Commit(msg) => {
            commit::apply(current_dir, &msg)?;
            println!("Commited: {msg}");
        }
        Command::Checkout(hash) => {
            checkout::checkout(current_dir, &hash)?;
            println!("Moved to commit {hash}");
        }
        Command::Log => {
            let log = log::log(current_dir)?;
            print!("{log}");
        }
        Command::Gc => {
            let removed = Repo::discover(current_dir)?.gc()?;
            println!("Removed {removed} unreferenced object(s)");
        }
    }
    Ok(())
}
