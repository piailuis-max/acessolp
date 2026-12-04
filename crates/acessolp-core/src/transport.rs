use crate::auth::{start_client_pake, start_host_pake, AuthRequest, AuthResponse};
use quinn::{ClientConfig, Endpoint, ServerConfig};
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;

pub fn make_server_config() -> anyhow::Result<ServerConfig> {
    let cert = rcgen::generate_simple_self_signed(vec!["acessolp.local".into()])?;
    let cert_der = cert.cert.der().clone();
    let priv_key = rustls::pki_types::PrivateKeyDer::Pkcs8(cert.key_pair.serialize_der().into());
    let mut server_config = ServerConfig::with_single_cert(vec![cert_der], priv_key)?;
    let transport = Arc::get_mut(&mut server_config.transport).unwrap();
    transport.keep_alive_interval(Some(std::time::Duration::from_secs(5)));
    Ok(server_config)
}

pub async fn run_host_listener<F, Fut>(
    bind_addr: SocketAddr,
    pass_provider: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    on_session: F,
) -> anyhow::Result<()>
where
    F: Fn(quinn::Connection) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
{
    let endpoint = Endpoint::server(make_server_config()?, bind_addr)?;
    let on_session = Arc::new(on_session);
    tracing::info!("AcessoLP Host escutando em {}", endpoint.local_addr()?);

    while let Some(incoming) = endpoint.accept().await {
        let valid_passes = pass_provider();
        let handler = on_session.clone();
        tokio::spawn(async move {
            if let Ok(conn) = incoming.await {
                if authenticate_peer_any(&conn, &valid_passes).await.is_ok() {
                    let _ = handler(conn).await;
                }
            }
        });
    }
    Ok(())
}

async fn authenticate_peer(conn: &quinn::Connection, host_password: &str) -> anyhow::Result<()> {
    let (mut send, mut recv) = conn.accept_bi().await?;
    let req: AuthRequest = bincode::deserialize(&recv.read_to_end(4096).await?)?;
    match req {
        AuthRequest::PasswordPake { client_id, pake_msg } => {
            let (state, host_msg) = start_host_pake(host_password);
            let key = state.finish(&pake_msg).map_err(|_| anyhow::anyhow!("Erro SPAKE2"))?;
            let resp = AuthResponse::PakeChallenge {
                pake_msg: host_msg,
                key_confirmation: key[..16].to_vec(),
            };
            send.write_all(&bincode::serialize(&resp)?).await?;
            send.finish()?;
            tracing::info!("Cliente {} autenticado!", client_id);
            Ok(())
        }
        _ => anyhow::bail!("M├®todo n├úo suportado"),
    }
}

pub async fn connect_to_peer(peer_addr: SocketAddr, password: &str) -> anyhow::Result<quinn::Connection> {
    let mut crypto = rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(SkipServerVerification))
        .with_no_client_auth();
    crypto.alpn_protocols = vec![b"acessolp-v1".to_vec()];
    let client_config = ClientConfig::new(Arc::new(quinn::crypto::rustls::QuicClientConfig::try_from(crypto)?));
    let mut endpoint = Endpoint::client("0.0.0.0:0".parse()?)?;
    endpoint.set_default_client_config(client_config);

    let conn = endpoint.connect(peer_addr, "acessolp.local")?.await?;
    let (mut send, mut recv) = conn.open_bi().await?;
    let (state, client_msg) = start_client_pake(password);
    let req = AuthRequest::PasswordPake { client_id: "cliente-admin".into(), pake_msg: client_msg };
    send.write_all(&bincode::serialize(&req)?).await?;
    send.finish()?;

    let resp: AuthResponse = bincode::deserialize(&recv.read_to_end(4096).await?)?;
    if let AuthResponse::PakeChallenge { pake_msg, key_confirmation } = resp {
        let key = state.finish(&pake_msg).map_err(|_| anyhow::anyhow!("Erro SPAKE2"))?;
        if key[..16] != key_confirmation[..] {
            anyhow::bail!("Senha inv├ílida!");
        }
    }
    Ok(conn)
}

#[derive(Debug)]
struct SkipServerVerification;
impl rustls::client::danger::ServerCertVerifier for SkipServerVerification {
    fn verify_server_cert(&self, _: &rustls::pki_types::CertificateDer<'_>, _: &[rustls::pki_types::CertificateDer<'_>], _: &rustls::pki_types::ServerName<'_>, _: &[u8], _: rustls::pki_types::UnixTime) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &rustls::pki_types::CertificateDer<'_>, _: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(&self, _: &[u8], _: &rustls::pki_types::CertificateDer<'_>, _: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        vec![rustls::SignatureScheme::ECDSA_NISTP256_SHA256, rustls::SignatureScheme::ED25519]
    }
}

async fn authenticate_peer_any(conn: &quinn::Connection, passwords: &[String]) -> anyhow::Result<()> {
    for pass in passwords {
        if pass.is_empty() { continue; }
        if authenticate_peer(conn, pass).await.is_ok() {
            return Ok(());
        }
    }
    anyhow::bail!("Falha na autenticacao SPAKE2")
}
