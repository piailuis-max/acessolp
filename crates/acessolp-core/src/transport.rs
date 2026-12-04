use crate::auth::{HostHandshake, ClientHandshake};
use crate::identity::generate_self_signed_cert;
use quinn::{ClientConfig, Endpoint, ServerConfig};
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub async fn run_host_listener<F, Fut>(
    bind_addr: SocketAddr,
    pass_provider: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    on_session: F,
) -> anyhow::Result<()>
where
    F: Fn(quinn::Connection) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
{
    let (cert, key) = generate_self_signed_cert()?;
    let server_config = ServerConfig::with_single_cert(vec![cert], key)?;
    let endpoint = Endpoint::server(server_config, bind_addr)?;
    let handler = Arc::new(on_session);

    while let Some(incoming) = endpoint.accept().await {
        let valid_passwords = pass_provider();
        let session_cb = handler.clone();

        tokio::spawn(async move {
            let Ok(conn) = incoming.await else { return };
            let Ok((mut send, mut recv)) = conn.accept_bi().await else { return };

            let mut len_buf = [0u8; 2];
            if recv.read_exact(&mut len_buf).await.is_err() { return; }
            let msg_len = u16::from_be_bytes(len_buf) as usize;
            if msg_len > 512 { return; }

            let mut client_msg = vec![0u8; msg_len];
            if recv.read_exact(&mut client_msg).await.is_err() { return; }

            let mut authenticated = false;
            for candidate_pass in valid_passwords {
                if candidate_pass.is_empty() { continue; }
                let (hs, server_msg) = HostHandshake::start(&candidate_pass);
                if hs.verify(&client_msg).is_ok() {
                    let resp_len = (server_msg.len() as u16).to_be_bytes();
                    if send.write_all(&resp_len).await.is_ok() && send.write_all(&server_msg).await.is_ok() {
                        authenticated = true;
                    }
                    break;
                }
            }

            if authenticated {
                let _ = session_cb(conn).await;
            } else {
                conn.close(1u32.into(), b"auth_failed");
            }
        });
    }
    Ok(())
}

pub async fn connect_to_peer(remote_addr: SocketAddr, password: &str) -> anyhow::Result<quinn::Connection> {
    let mut crypto = rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(SkipServerVerification))
        .with_no_client_auth();
    crypto.alpn_protocols = vec![b"acessolp-1".to_vec()];

    let mut endpoint = Endpoint::client("0.0.0.0:0".parse()?)?;
    endpoint.set_default_client_config(ClientConfig::new(Arc::new(
        quinn::crypto::rustls::QuicClientConfig::try_from(crypto)?,
    )));

    let conn = endpoint.connect(remote_addr, "acessolp.local")?.await?;
    let (mut send, mut recv) = conn.open_bi().await?;

    let (hs, client_msg) = ClientHandshake::start(password);
    send.write_all(&(client_msg.len() as u16).to_be_bytes()).await?;
    send.write_all(&client_msg).await?;

    let mut resp_len_buf = [0u8; 2];
    recv.read_exact(&mut resp_len_buf).await?;
    let resp_len = u16::from_be_bytes(resp_len_buf) as usize;
    let mut server_msg = vec![0u8; resp_len];
    recv.read_exact(&mut server_msg).await?;

    hs.finish(&server_msg)?;
    Ok(conn)
}

#[derive(Debug)]
struct SkipServerVerification;

impl rustls::client::danger::ServerCertVerifier for SkipServerVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &rustls::pki_types::CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &rustls::pki_types::CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        vec![
            rustls::SignatureScheme::ECDSA_NISTP256_SHA256,
            rustls::SignatureScheme::ED25519,
            rustls::SignatureScheme::RSA_PSS_SHA256,
        ]
    }
}
