use nos_management::transport::{IO_TIMEOUT, REQUEST, Request, exchange};
use std::{
    env,
    io::{self, BufRead, IsTerminal, Read, Write},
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
                let Some(input) = prompt(&mut stdin, |command| {
                    id += 1;
                    let reply = rt.block_on(exchange(&mut stream, &Request { id, command }))?;
                    Ok(reply.output)
                })?
                else {
                    break;
                };
                line = input;
            } else if stdin.read_line(&mut line)? == 0 {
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
        let mut response = rt.block_on(exchange(
            &mut stream,
            &Request {
                id,
                command: line.trim().to_owned(),
            },
        ))?;
        while response.more {
            let mut out = io::stdout().lock();
            writeln!(out, "{}", response.output)?;
            out.flush()?;
            drop(out);
            response = rt.block_on(nos_management::transport::response(&mut stream, id))?;
        }
        if !response.ok {
            eprintln!(
                "error: {}",
                response.error.as_deref().unwrap_or("command failed")
            );
            if !interactive {
                return Ok(false);
            }
        } else if !response.output.is_empty() {
            writeln!(io::stdout(), "{}", response.output.trim_end())?;
        }
        if single || response.close {
            break;
        }
    }
    Ok(true)
}

use nix::sys::termios::{self, LocalFlags, SetArg, SpecialCharacterIndices, Termios};
struct Restore(Termios);
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = termios::tcsetattr(io::stdin(), SetArg::TCSANOW, &self.0);
    }
}

// Only a TTY uses character-at-a-time input. Completion goes through the
// current connection so candidate and interface context cannot diverge.
fn prompt(
    input: &mut io::StdinLock<'_>,
    mut complete: impl FnMut(String) -> io::Result<String>,
) -> io::Result<Option<String>> {
    let saved = Restore(termios::tcgetattr(&*input)?);
    let mut t = saved.0.clone();
    t.local_flags
        .remove(LocalFlags::ICANON | LocalFlags::ECHO | LocalFlags::ISIG);
    t.control_chars[SpecialCharacterIndices::VMIN as usize] = 1;
    t.control_chars[SpecialCharacterIndices::VTIME as usize] = 0;
    termios::tcsetattr(&*input, SetArg::TCSANOW, &t)?;
    let mut bytes = Vec::new();
    print!("nos> ");
    loop {
        io::stdout().flush()?;
        let mut b = [0];
        if input.read(&mut b)? == 0 {
            return Ok(None);
        }
        match b[0] {
            3 | 4 => {
                println!();
                return Ok(None);
            }
            b'\n' | b'\r' => {
                println!();
                return String::from_utf8(bytes).map(Some).map_err(io::Error::other);
            }
            8 | 127 => {
                if let Some(mut last) = bytes.pop() {
                    while last & 0xc0 == 0x80 && !bytes.is_empty() {
                        last = bytes.pop().unwrap();
                    }
                    print!("\x08 \x08");
                }
            }
            b'\t' => {
                let line = String::from_utf8_lossy(&bytes);
                let list = complete(format!("{line}\t"))?;
                if !list.is_empty() && !list.contains('\n') && !list.starts_with('<') {
                    let start = line
                        .rfind(char::is_whitespace)
                        .map_or(0, |i| i + line[i..].chars().next().unwrap().len_utf8());
                    if let Some(rest) = list.strip_prefix(&line[start..]) {
                        print!("{rest} ");
                        bytes.extend_from_slice(rest.as_bytes());
                        bytes.push(b' ');
                    }
                } else {
                    print!("\n{list}\nnos> {line}")
                }
            }
            c if c >= 32 => {
                bytes.push(c);
                io::stdout().write_all(&b)?;
            }
            _ => {}
        }
        if bytes.len() > REQUEST {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "command too long",
            ));
        }
    }
}
