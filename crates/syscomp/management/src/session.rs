use crate::{
    server::Management,
    transport::{self, IO_TIMEOUT, REQUEST, RESPONSE, Request, Response},
};
use nos_platform::config::tables::Candidate;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{io::AsyncReadExt, net::UnixStream, time::timeout};

#[derive(Default)]
pub(crate) struct Session {
    pub candidate: Option<Candidate>,
    pub base: u64,
    #[cfg(feature = "interface")]
    pub interface: Option<String>,
    pub close: bool,
}
// Only the request currently on the stack can emit continuation frames.
pub(crate) struct Frames<'a> {
    #[cfg_attr(not(any(feature = "route", feature = "forwarding")), allow(dead_code))]
    stream: &'a mut UnixStream,
    id: u64,
    failed: bool,
}
#[cfg(any(feature = "route", feature = "forwarding"))]
impl Frames<'_> {
    pub async fn pages<K>(
        &mut self,
        ns: &mut u64,
        mut read: impl FnMut(Option<K>, usize, &mut u64) -> Result<(String, Option<K>), String>,
    ) -> Result<String, String> {
        const PAGE_SIZE: usize = 256;
        let mut after = None;
        loop {
            let (output, next) = read(after, PAGE_SIZE, ns)?;
            let Some(key) = next else { return Ok(output) };
            let part = Response {
                id: self.id,
                ok: true,
                more: true,
                output,
                ..Default::default()
            };
            if !matches!(
                timeout(IO_TIMEOUT, transport::write(self.stream, &part, RESPONSE)).await,
                Ok(Ok(()))
            ) {
                // A partial frame cannot be followed by another response.
                self.failed = true;
                return Err("stream interrupted".into());
            }
            after = Some(key);
            tokio::task::yield_now().await;
        }
    }
}
impl Session {
    pub async fn serve(mut self, mut stream: UnixStream, m: Arc<Management>) {
        loop {
            // Idle sessions may wait longer than a partial frame.
            let Ok(Ok(first)) = timeout(Duration::from_secs(120), stream.read_u8()).await else {
                break;
            };
            let mut reply = match timeout(
                IO_TIMEOUT,
                transport::read_rest::<Request>(&mut stream, REQUEST, first),
            )
            .await
            {
                Ok(Ok(request)) => {
                    let started = Instant::now();
                    let mut query_ns = 0;
                    let mut frames = Frames {
                        stream: &mut stream,
                        id: request.id,
                        failed: false,
                    };
                    let result = self
                        .execute(&m, &request.command, &mut query_ns, &mut frames)
                        .await;
                    if frames.failed {
                        break;
                    }

                    let mut r = Response {
                        id: frames.id,
                        ok: result.is_ok(),
                        close: self.close,
                        query_ns,
                        execute_ns: started.elapsed().as_nanos() as u64,
                        ..Default::default()
                    };
                    match result {
                        Ok(out) => r.output = out,
                        Err(err) => r.error = Some(err),
                    }
                    r
                }
                Ok(Err(e)) => Response {
                    error: Some(e.to_string()),
                    close: true,
                    ..Default::default()
                },
                Err(_) => Response {
                    error: Some("request timeout".into()),
                    close: true,
                    ..Default::default()
                },
            };
            if reply.output.len() > RESPONSE / 2 {
                reply.output.clear();
                reply.error = Some("output too large, narrow the query".into());
                reply.ok = false;
            }
            if !matches!(
                timeout(IO_TIMEOUT, transport::write(&mut stream, &reply, RESPONSE)).await,
                Ok(Ok(()))
            ) || reply.close
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    }
}

#[cfg(all(test, any(feature = "route", feature = "forwarding")))]
mod tests {
    use super::*;
    #[test]
    fn bounded_stream_failure_and_disconnect() {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let (mut tx, mut rx) = UnixStream::pair().unwrap();
                let mut frames = Frames {
                    stream: &mut tx,
                    id: 7,
                    failed: false,
                };
                let mut count = 0;
                let result = frames
                    .pages(&mut 0, |last, _, _| {
                        count += 1;
                        if last.is_some() {
                            Err("business unavailable".into())
                        } else {
                            Ok(("header\nrow".into(), Some(1)))
                        }
                    })
                    .await;
                assert_eq!(count, 2);
                assert_eq!(result.unwrap_err(), "business unavailable");
                let part: Response = transport::read(&mut rx, RESPONSE).await.unwrap();
                assert!(part.ok && part.more && part.id == 7);
                drop(rx);
                count = 0;
                let result = frames
                    .pages(&mut 0, |_, _, _| {
                        count += 1;
                        Ok(("x".into(), Some(1)))
                    })
                    .await;
                assert!(result.is_err() && frames.failed);
                assert_eq!(count, 1);
            });
    }
}
