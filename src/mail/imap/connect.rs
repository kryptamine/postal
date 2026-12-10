use std::{fmt::Debug, io, sync::Arc, time::Duration};

use socket2::{SockRef, TcpKeepalive};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
    time::error::Elapsed,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{ClientConfig, RootCertStore, crypto::ring, pki_types::ServerName},
};

use super::Error;
use crate::account::config::Imap;

/// How long a server may take to accept, finish TLS and greet: a silent
/// one would otherwise hold the Account at `Connecting` for good.
const PATIENCE: Duration = Duration::from_secs(20);

/// A connection idle this long is probed every `PROBE_EVERY`, and dropped
/// after `PROBES` go unanswered: a half-open socket fails in about a minute
/// rather than at the end of IDLE.
const IDLE_BEFORE_PROBE: Duration = Duration::from_secs(30);
const PROBE_EVERY: Duration = Duration::from_secs(10);
const PROBES: u32 = 3;

pub trait Transport: AsyncRead + AsyncWrite + Unpin + Send + Debug {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send + Debug> Transport for T {}

/// Opens TCP, wrapped in TLS unless the config allowed plaintext.
pub async fn connect(imap: &Imap) -> Result<Box<dyn Transport>, Error> {
    let address = format!("{}:{}", imap.host, imap.port);
    let connect_error = |source| Error::Connect {
        address: address.clone(),
        source,
    };

    let tcp = TcpStream::connect((imap.host.as_str(), imap.port))
        .await
        .map_err(connect_error)?;
    // Nagle holds a small write until the last one is ACKed, and Linux
    // delays that ACK 40ms: every IMAP round trip would pay it.
    tcp.set_nodelay(true).map_err(connect_error)?;
    let keepalive = TcpKeepalive::new()
        .with_time(IDLE_BEFORE_PROBE)
        .with_interval(PROBE_EVERY)
        .with_retries(PROBES);
    SockRef::from(&tcp)
        .set_tcp_keepalive(&keepalive)
        .map_err(connect_error)?;
    if !imap.tls {
        return Ok(Box::new(tcp));
    }

    #[expect(
        deprecated,
        reason = "ring lacks post-quantum key exchange; only aws-lc-rs has it"
    )]
    let provider = ring::default_provider();
    let config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|e| connect_error(io::Error::other(e)))?
        .with_root_certificates(RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        })
        .with_no_client_auth();
    let name = ServerName::try_from(imap.host.clone())
        .map_err(|e| connect_error(io::Error::new(io::ErrorKind::InvalidInput, e)))?;
    let tls = TlsConnector::from(Arc::new(config))
        .connect(name, tcp)
        .await
        .map_err(connect_error)?;
    Ok(Box::new(tls))
}

/// Tests set `POSTAL_IMAP_PATIENCE` in seconds, to wait less than `PATIENCE`.
pub fn patience() -> Duration {
    std::env::var("POSTAL_IMAP_PATIENCE")
        .ok()
        .and_then(|secs| secs.parse().ok())
        .map_or(PATIENCE, Duration::from_secs)
}

pub fn timed_out(imap: &Imap, elapsed: Elapsed) -> Error {
    Error::Connect {
        address: format!("{}:{}", imap.host, imap.port),
        source: io::Error::new(io::ErrorKind::TimedOut, elapsed),
    }
}
