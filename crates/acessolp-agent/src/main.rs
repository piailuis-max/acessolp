mod capture;
mod desktop;
mod features;
mod service;
mod session;

use acessolp_core::identity::DeviceIdentity;
use acessolp_core::lan::LanDiscovery;
use acessolp_core::transport::run_host_listener;
use std::sync::Arc;
use tracing::info;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--service") {
        #[cfg(windows)]
        service::run_windows_service()?;
        return Ok(());
    }

    let identity = DeviceIdentity::generate();
    let port: u16 = 45890;
    let hostname = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "WINDOWS-HOST".into());

    info!("Iniciando AcessoLP Agent | ID: {} | Porta: {}", identity.device_id, port);

    let lan = LanDiscovery::new()?;
    lan.advertise(&identity.device_id, &hostname, port, env!("CARGO_PKG_VERSION"))?;

    let pass_provider = Arc::new(|| vec!["SenhaSecreta123".to_string()]);
    run_host_listener(format!("0.0.0.0:{}", port).parse()?, pass_provider, |conn| async move {
        session::handle_remote_session(conn).await
    })
    .await
}
