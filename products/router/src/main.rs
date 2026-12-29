//! Single Linux router instance, scoped to the caller's network namespace.
mod args;
mod product;
use std::{env, process::ExitCode, time::Instant};
fn main() -> ExitCode {
    let start = Instant::now();
    let options = match args::Args::parse(env::args().skip(1)) {
        Ok(Some(args)) => args,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nos-router: {e}");
            return ExitCode::from(2);
        }
    };
    eprintln!("process={} pid={}", args::VERSION, std::process::id());
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("runtime: {e}"))
        .and_then(|rt| rt.block_on(product::run(options, start)));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nos-router: {e}");
            ExitCode::FAILURE
        }
    }
}
