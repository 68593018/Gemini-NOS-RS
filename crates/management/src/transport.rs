use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{io, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
};

pub const REQUEST: usize = 8192;
pub const RESPONSE: usize = 8 * 1024 * 1024;
pub const IO_TIMEOUT: Duration = Duration::from_secs(5);
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: u64,
    pub command: String,
}
#[derive(Serialize, Deserialize, Debug, Default)]
pub struct Response {
    pub id: u64,
    pub ok: bool,
    pub output: String,
    pub error: Option<String>,
    pub close: bool,
    pub query_ns: u64,
    pub execute_ns: u64,
}
pub async fn read<T: DeserializeOwned>(s: &mut UnixStream, max: usize) -> io::Result<T> {
    let first = s.read_u8().await?;
    read_rest(s, max, first).await
}
pub(crate) async fn read_rest<T: DeserializeOwned>(
    s: &mut UnixStream,
    max: usize,
    first: u8,
) -> io::Result<T> {
    let mut header = [first; 4];
    s.read_exact(&mut header[1..]).await?;
    let n = u32::from_be_bytes(header) as usize;
    if n == 0 || n > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid frame length",
        ));
    }
    let mut buf = vec![0; n];
    s.read_exact(&mut buf).await?;
    serde_json::from_slice(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
pub async fn write<T: Serialize>(s: &mut UnixStream, value: &T, max: usize) -> io::Result<()> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    s.write_u32(bytes.len() as u32).await?;
    s.write_all(&bytes).await
}
#[cfg(feature = "client")]
pub async fn exchange(s: &mut UnixStream, request: &Request) -> io::Result<Response> {
    tokio::time::timeout(IO_TIMEOUT * 2, async {
        write(s, request, REQUEST).await?;
        let response: Response = read(s, RESPONSE).await?;
        if response.id != request.id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "response ID mismatch",
            ));
        }
        Ok(response)
    })
    .await?
}
