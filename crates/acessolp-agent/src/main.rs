use acessolp_core::{identity::DeviceIdentity, lan::LanDiscovery, transport::run_host_listener};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let id = DeviceIdentity::generate();
    let port = 45890;
    println!("=== AcessoLP Host ===");
    println!("ID: {}", id.device_id);
    let lan = LanDiscovery::new()?;
    lan.advertise(&id.device_id, "PC-SUPORTE-01", port, "0.1.0")?;
    run_host_listener(format!("0.0.0.0:{}", port).parse()?, "SenhaSecreta123".into()).await
}
