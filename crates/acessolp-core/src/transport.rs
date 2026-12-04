use crate::auth::{start_client_pake, start_host_pake, AuthRequest, AuthResponse};
use quinn::{ClientConfig, Endpoint, ServerConfig};
use std::future::Future;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use once_cell::sync::Lazy;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub static LAST_NET_ERROR: Lazy<Mutex<String>> = Lazy::new(|| Mutex::new(String::new()));

pub fn set_last_error(msg: impl Into<String>) {
    *LAST_NET_ERROR.lock().unwrap() = msg.into();
}

pub fn make_server_config() -> anyhow::Result<ServerConfig> {
    let cert = rcgen::generate_simple_self_signed(vec!["acessolp.local".into()])?;
    let cert_der = cert.cert.der().clone();
    let priv_key = rustls::pki_types::PrivateKeyDer::Pkcs8(cert.key_pair.serialize_der().into());

    let mut tls_config = rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert_der], priv_key)?;
    tls_config.alpn_protocols = vec![b"acessolp-v1".to_vec()];

    let mut server_config = ServerConfig::with_crypto(Arc::new(
        quinn::crypto::rustls::QuicServerConfig::try_from(tls_config)?,
    ));
    let transport = Arc::get_mut(&mut server_config.transport).unwrap();
    transport.keep_alive_interval(Some(std::time::Duration::from_secs(5)));
    Ok(server_config)
}

async fn write_frame(send: &mut quinn::SendStream, data: &[u8]) -> anyhow::Result<()> {
    send.write_all(&(data.len() as u32).to_be_bytes()).await?;
    send.write_all(data).await?;
    Ok(())
}

async fn read_frame(recv: &mut quinn::RecvStream) -> anyhow::Result<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    recv.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > 65536 {
        anyhow::bail!("Frame excedeu limite de 64KB");
    }
    let mut buf = vec![0u8; len];
    recv.read_exact(&mut buf).await?;
    Ok(buf)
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
                if authenticate_peer_multi(&conn, &valid_passes).await.is_ok() {
                    let _ = handler(conn).await;
                } else {
                    conn.close(1u32.into(), b"auth_failed");
                }
            }
        });
    }
    Ok(())
}

async fn authenticate_peer_multi(conn: &quinn::Connection, passwords: &[String]) -> anyhow::Result<()> {
    let (mut send, mut recv) = conn.accept_bi().await?;
    let req: AuthRequest = bincode::deserialize(&read_frame(&mut recv).await?)?;

    match req {
        AuthRequest::PasswordPake { client_id, pake_msg } => {
            // Desempacota a lista de client_msgs enviados pelo cliente (suporta 1 ou N tentativas)
            let client_msgs: Vec<Vec<u8>> = bincode::deserialize(&pake_msg)
                .unwrap_or_else(|_| vec![pake_msg]);

            let active_passwords: Vec<&String> = passwords.iter().filter(|p| !p.is_empty()).collect();
            if active_passwords.is_empty() {
                anyhow::bail!("Nenhuma senha ativa no host");
            }

            // Gera um desafio (host_msg, expected_proof) para cada senha ativa usando o client_msg correspondente
            let mut host_msgs: Vec<Vec<u8>> = Vec::new();
            let mut expected_proofs: Vec<Vec<u8>> = Vec::new();

            for (idx, pass) in active_passwords.iter().enumerate() {
                let c_msg = client_msgs.get(idx).unwrap_or(&client_msgs[0]);
                let (state, host_msg) = start_host_pake(pass);
                if let Ok(key) = state.finish(c_msg) {
                    host_msgs.push(host_msg);
                    expected_proofs.push(key[..16].to_vec());
                }
            }

            let resp = AuthResponse::PakeChallenge {
                pake_msg: bincode::serialize(&host_msgs)?,
                key_confirmation: Vec::new(),
            };
            write_frame(&mut send, &bincode::serialize(&resp)?).await?;

            // Recebe todas as provas calculadas pelo cliente e verifica se alguma bate
            let client_proofs: Vec<Vec<u8>> = bincode::deserialize(&read_frame(&mut recv).await?)?;
            let valid = expected_proofs.iter().any(|exp| client_proofs.contains(exp));

            if valid {
                write_frame(&mut send, &bincode::serialize(&AuthResponse::Approved { session_token: [0u8; 32] })?).await?;
                send.finish()?;
                tracing::info!("Cliente {} autenticado com sucesso!", client_id);
                Ok(())
            } else {
                let _ = write_frame(&mut send, &bincode::serialize(&AuthResponse::Rejected("Senha incorreta".into()))?).await;
                let _ = send.finish();
                anyhow::bail!("Senha invalida para {}", client_id);
            }
        }
        _ => anyhow::bail!("Metodo nao suportado"),
    }
}

pub async fn connect_to_peer(peer_addr: SocketAddr, password: &str) -> anyhow::Result<(Endpoint, quinn::Connection)> {
    set_last_error("");
    let mut crypto = rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(SkipServerVerification))
        .with_no_client_auth();
    crypto.alpn_protocols = vec![b"acessolp-v1".to_vec()];
    let client_config = ClientConfig::new(Arc::new(quinn::crypto::rustls::QuicClientConfig::try_from(crypto)?));
    let mut endpoint = Endpoint::client("0.0.0.0:0".parse()?)?;
    endpoint.set_default_client_config(client_config);

    let connecting = endpoint
        .connect(peer_addr, "acessolp.local")
        .map_err(|e| {
            let msg = format!("Erro socket QUIC ({}): {}", peer_addr, e);
            set_last_error(&msg);
            anyhow::anyhow!(msg)
        })?;

    let conn = tokio::time::timeout(std::time::Duration::from_secs(5), connecting)
        .await
        .map_err(|_| {
            let msg = format!("Timeout UDP (5s) ao conectar em {} - verifique Firewall/Wi-Fi", peer_addr);
            set_last_error(&msg);
            anyhow::anyhow!(msg)
        })?
        .map_err(|e| {
            let msg = format!("Falha handshake TLS/QUIC em {}: {}", peer_addr, e);
            set_last_error(&msg);
            anyhow::anyhow!(msg)
        })?;

    let (mut send, mut recv) = conn.open_bi().await.map_err(|e| {
        let msg = format!("Erro ao abrir stream: {}", e);
        set_last_error(&msg);
        anyhow::anyhow!(msg)
    })?;

    // Cria 2 estados SPAKE2 independentes para suportar senha temporaria + senha Acesso Facil simultaneamente
    let (state0, c_msg0) = start_client_pake(password);
    let (state1, c_msg1) = start_client_pake(password);
    let states = vec![state0, state1];
    let packed_c_msgs = bincode::serialize(&vec![c_msg0, c_msg1])?;

    let req = AuthRequest::PasswordPake {
        client_id: "cliente-acessolp".into(),
        pake_msg: packed_c_msgs,
    };
    write_frame(&mut send, &bincode::serialize(&req)?).await?;

    let raw_resp = tokio::time::timeout(std::time::Duration::from_secs(5), read_frame(&mut recv))
        .await
        .map_err(|_| {
            let msg = "Timeout aguardando resposta SPAKE2 do host".to_string();
            set_last_error(&msg);
            anyhow::anyhow!(msg)
        })??;

    let resp: AuthResponse = bincode::deserialize(&raw_resp)?;
    let AuthResponse::PakeChallenge { pake_msg, .. } = resp else {
        let msg = "Desafio PAKE invalido recebido do host".to_string();
        set_last_error(&msg);
        anyhow::bail!(msg);
    };

    let host_msgs: Vec<Vec<u8>> = bincode::deserialize(&pake_msg)?;
    let mut proofs: Vec<Vec<u8>> = Vec::new();
    for (idx, state) in states.into_iter().enumerate() {
        if let Some(h_msg) = host_msgs.get(idx) {
            if let Ok(key) = state.finish(h_msg) {
                proofs.push(key[..16].to_vec());
            }
        }
    }

    write_frame(&mut send, &bincode::serialize(&proofs)?).await?;
    send.finish()?;

    let final_resp: AuthResponse = bincode::deserialize(&read_frame(&mut recv).await?)?;
    match final_resp {
        AuthResponse::Approved { .. } => Ok((endpoint, conn)),
        AuthResponse::Rejected(msg) => {
            let err = format!("Host rejeitou: {}", msg);
            set_last_error(&err);
            anyhow::bail!(err)
        }
        _ => {
            let err = "Resposta inesperada na autenticacao".to_string();
            set_last_error(&err);
            anyhow::bail!(err)
        }
    }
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
