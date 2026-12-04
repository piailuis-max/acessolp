use acessolp_core::{lan::LanDiscovery, transport::connect_to_peer};
use std::net::SocketAddr;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let lan = LanDiscovery::new()?;
    let mut rx = lan.browse()?;
    println!("AcessoLP - Procurando computadores Online (LAN)...");
    if let Some(peer) = rx.recv().await {
        println!("Encontrado: {} [ID: {}] em {}:{}", peer.hostname, peer.device_id, peer.ip, peer.port);
        let _conn = connect_to_peer(SocketAddr::new(peer.ip, peer.port), "SenhaSecreta123").await?;
        println!("Túnel criptografado estabelecido!");
    }
    Ok(())
}
