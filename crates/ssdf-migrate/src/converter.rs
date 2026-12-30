use super::{Document, Failure, Value};
use std::{
  env,
  io::{self, Write},
  path::Path,
  process::Stdio,
  time::Duration,
};
use tokio::{
  io::{AsyncReadExt, AsyncWriteExt},
  process::Command,
  time::timeout,
};

struct Input {
  bytes: Vec<u8>,
  limit: usize,
}

impl Write for Input {
  fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
    if buf.len() > self.limit - self.bytes.len() {
      return Err(io::ErrorKind::FileTooLarge.into());
    }
    self.bytes.extend_from_slice(buf);
    Ok(buf.len())
  }
  fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Pass one body over pipes. The converter never inherits
/// DB credentials, the terminal or any error destination.
pub async fn convert(
  value: &Value,
  path: &Path,
  max_bytes: usize,
) -> Result<Document, Failure> {
  // JSON may expand a single byte to six ASCII bytes.
  let limit = max_bytes
    .saturating_mul(6)
    .saturating_add(4096)
    .min(512 * 1024 * 1024);
  let mut input = Input {
    bytes: Vec::new(),
    limit,
  };
  serde_json::to_writer(&mut input, value)
    .map_err(|_| Failure::Converter)?;

  let mut child = Command::new("node")
    .arg("--")
    .arg(path)
    .arg("--require-upgrade")
    .env_clear()
    .env(
      "PATH",
      env::var_os("PATH").ok_or(Failure::ConverterStart)?,
    )
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .kill_on_drop(true)
    .spawn()
    .map_err(|_| Failure::ConverterStart)?;
  let mut stdin =
    child.stdin.take().ok_or(Failure::ConverterStart)?;
  let stdout =
    child.stdout.take().ok_or(Failure::ConverterStart)?;
  let mut bytes = Vec::new();

  // Drain while writing. A converter that writes first or
  // exceeds the cap must never deadlock the migration.
  let send = async move {
    stdin.write_all(&input.bytes).await?;
    stdin.shutdown().await
  };
  let read = async {
    let mut reader = stdout.take(limit as u64 + 1);
    reader.read_to_end(&mut bytes).await?;
    if bytes.len() > limit {
      return Err(io::ErrorKind::FileTooLarge.into());
    }
    Ok::<_, io::Error>(())
  };
  let transfer =
    async { tokio::try_join!(send, read, child.wait()) };
  match timeout(Duration::from_secs(120), transfer).await {
    Ok(Ok(((), (), status))) if status.success() => {}
    _ => {
      let _ = child.start_kill();
      let _ = child.wait().await;
      return Err(Failure::Converter);
    }
  }
  serde_json::from_slice(&bytes)
    .map_err(|_| Failure::InvalidBody)
}
