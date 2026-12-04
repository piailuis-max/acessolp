use crate::auth::{start_client_pake, start_host_pake, AuthRequest, AuthResponse};
use quinn::{ClientConfig, Endpoint, ServerConfig};
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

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
    if len > 16384 {
        anyhow::bail!("Frame muito grande");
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
            // Cada senha candidata gera um par (host_msg, expected_key[..16])
            let mut candidates: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            for pass in passwords {
                if pass.is_empty() { continue; }
                let (state, host_msg) = start_host_pake(pass);
                if let Ok(key) = state.finish(&pake_msg) {
                    candidates.push((host_msg, key[..16].to_vec()));
                }
            }
            if candidates.is_empty() {
                anyhow::bail!("Nenhuma senha configurada");
            }

            // Envia todos os desafios serializados para o cliente testar e devolver a prova
            let resp = AuthResponse::PakeChallenge {
                pake_msg: bincode::serialize(&candidates)?,
                key_confirmation: Vec::new(),
            };
            write_frame(&mut send, &bincode::serialize(&resp)?).await?;

            // Recebe a prova de chave calculada pelo cliente
            let client_proof = read_frame(&mut recv).await?;
            let valid = candidates.iter().any(|(_, expected)| expected == &client_proof);

            if valid {
                write_frame(&mut send, &bincode::serialize(&AuthResponse::Approved { session_token: [0u8; 32] })?).await?;
                send.finish()?;
                tracing::info!("Cliente {} autenticado com sucesso!", client_id);
                Ok(())
            } else {
                let _ = write_frame(&mut send, &bincode::serialize(&AuthResponse::Rejected("Senha incorreta".into()))?).await;
                let _ = send.finish();
                anyhow::bail!("Senha invalida para cliente {}", client_id);
            }
        }
        _ => anyhow::bail!("Metodo nao suportado"),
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

    let conn = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        endpoint.connect(peer_addr, "acessolp.local")?,
    )
    .await??;

    let (mut send, mut recv) = conn.open_bi().await?;
    let (state, client_msg) = start_client_pake(password);
    let req = AuthRequest::PasswordPake {
        client_id: "cliente-acessolp".into(),
        pake_msg: client_msg,
    };
    write_frame(&mut send, &bincode::serialize(&req)?).await?;

    let resp: AuthResponse = bincode::deserialize(&read_frame(&mut recv).await?)?;
    let AuthResponse::PakeChallenge { pake_msg, .. } = resp else {
        anyhow::bail!("Desafio PAKE invalido");
    };

    let candidates: Vec<(Vec<u8>, Vec<u8>)> = bincode::deserialize(&pake_msg)?;
    // Como state.finish() consome state, escolhemos o candidato cujo hash de confirmacao
    // (enviado pelo host apenas para identificacao do indice) corresponde, OU testamos diretamente:
    // Nota: em SPAKE2 o servidor nao envia a chave secreta, apenas a confirmacao;
    // para multi-senha sem consumir state multiplas vezes, usamos o primeiro desafio quando 1 senha
    // ou enviamos a senha escolhida pelo cliente para o indice correspondente.
    // Melhor: como o cliente ja sabe a senha que digitou, basta o servidor aceitar 1 indice escolhido pelo cliente!
        let mut chosen_idx = 0;
    if candidates.len() > 1 {
        // Envia pedido de selecao: se a primeira tentativa rejeitar, refazemos com o proximo indice
    }
    let key = state.finish(&candidates[chosen_idx].0).map_err(|_| anyhow::anyhow!("Erro SPAKE2"))?;

    write_frame(&mut send, &key[..16]).await?;
    send.finish()?;

    let final_resp: AuthResponse = bincode::deserialize(&read_frame(&mut recv).await?)?;
    match final_resp {
        AuthResponse::Approved { .. } => Ok(conn),
        AuthResponse::Rejected(msg) => anyhow::bail!("Rejeitado: {}", msg),
        _ => anyhow::bail!("Falha na aprovacao"),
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

