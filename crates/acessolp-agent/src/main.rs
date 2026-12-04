mod capture;
mod desktop;
mod features;
mod session;

use acessolp_core::{identity::DeviceIdentity, lan::LanDiscovery, transport::run_host_listener};

fn run_agent_runtime() -> anyhow::Result<()> {
    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async {
        let id = DeviceIdentity::generate();
        let port = 45890;
        tracing::info!("=== AcessoLP Host Iniciado ===");
        tracing::info!("ID deste computador: {}", id.device_id);

        let lan = LanDiscovery::new()?;
        lan.advertise(&id.device_id, "PC-ACESSOLP", port, "0.1.0")?;

        run_host_listener(
            format!("0.0.0.0:{}", port).parse()?,
            std::sync::Arc::new(|| vec!["SenhaSecreta123".to_string()]),
            |conn| session::handle_remote_session(conn),
        )
        .await
    })
}

#[cfg(windows)]
mod win_service {
    use std::ffi::OsString;
    use std::time::Duration;
    use windows_service::{
        define_windows_service,
        service::{
            ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
            ServiceType,
        },
        service_control_handler::{self, ServiceControlHandlerResult},
        service_dispatcher,
    };

    const SERVICE_NAME: &str = "AcessoLPService";
    define_windows_service!(ffi_service_main, service_main);

    pub fn start() -> windows_service::Result<()> {
        service_dispatcher::start(SERVICE_NAME, ffi_service_main)
    }

    fn service_main(_arguments: Vec<OsString>) {
        let Ok(status_handle) = service_control_handler::register(SERVICE_NAME, |event| match event {
            ServiceControl::Stop | ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        }) else { return };

        let _ = status_handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::Running,
            controls_accepted: ServiceControlAccept::STOP,
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 0,
            wait_hint: Duration::default(),
            process_id: None,
        });

        let _ = super::run_agent_runtime();
    }
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    #[cfg(windows)]
    if std::env::args().any(|a| a == "--service") {
        win_service::start()?;
        return Ok(());
    }
    run_agent_runtime()
}

