use crate::{
    server::Management,
    transport::{self, IO_TIMEOUT, REQUEST, RESPONSE, Request, Response},
};
use nos_model::Running;
use nos_platform::config::Transaction;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{io::AsyncReadExt, net::UnixStream, time::timeout};

#[derive(Default)]
pub(crate) struct Session {
    pub candidate: Option<Transaction<Running>>,
    #[cfg(feature = "interface")]
    pub interface: Option<String>,
    pub close: bool,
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
                    let result = self.execute(&m, &request.command, &mut query_ns).await;
                    let mut r = Response {
                        id: request.id,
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
