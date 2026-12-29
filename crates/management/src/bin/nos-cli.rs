use nos_management::transport::{IO_TIMEOUT, REQUEST, Request, exchange};
use std::{
    env,
    io::{self, BufRead, IsTerminal, Write},
    process::ExitCode,
};
use tokio::{net::UnixStream, time::timeout};

const USAGE: &str = "nos-cli --socket PATH [-c COMMAND]";
fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let (path, one) = match args.as_slice() {
        [help] if help == "--help" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        [flag, path] if flag == "--socket" => (path, None),
        [flag, path, c, line] if flag == "--socket" && c == "-c" => (path, Some(line.as_str())),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(path, one) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("nos-cli {path}: {e}");
            ExitCode::from(2)
        }
    }
}
fn run(path: &str, mut one: Option<&str>) -> io::Result<bool> {
    // Only this standalone client owns its I/O driver.
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut stream =
        rt.block_on(async { timeout(IO_TIMEOUT, UnixStream::connect(path)).await })??;
    let mut stdin = io::stdin().lock();
    let single = one.is_some();
    let interactive = !single && stdin.is_terminal();
    let mut id = 0;
    loop {
        let mut line = String::new();
        if let Some(text) = one.take() {
            line.push_str(text)
        } else {
            if interactive {
                print!("nos> ");
                io::stdout().flush()?;
            }
            if stdin.read_line(&mut line)? == 0 {
                break;
            }
            if line.trim().is_empty() {
                continue;
            }
        }
        if line.len() > REQUEST {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "command too long",
            ));
        }
        id += 1;
        let response = rt.block_on(exchange(
            &mut stream,
            &Request {
                id,
                command: line.trim().to_owned(),
            },
        ))?;
        if !response.ok {
            eprintln!(
                "error: {}",
                response.error.as_deref().unwrap_or("command failed")
            );
            if !interactive {
                return Ok(false);
            }
        } else if !response.output.is_empty() {
            println!("{}", response.output.trim_end());
        }
        if single || response.close {
            break;
        }
    }
    Ok(true)
}
