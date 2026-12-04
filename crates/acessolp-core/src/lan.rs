use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::net::IpAddr;
use tokio::sync::mpsc;

const SERVICE_TYPE: &str = "_acessolp._udp.local.";

#[derive(Debug, Clone)]
pub struct LanPeer {
    pub device_id: String,
    pub hostname: String,
    pub ip: IpAddr,
    pub port: u16,
    pub version: String,
}

pub struct LanDiscovery {
    daemon: ServiceDaemon,
}

impl LanDiscovery {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self { daemon: ServiceDaemon::new()? })
    }
    pub fn advertise(&self, device_id: &str, hostname: &str, port: u16, version: &str) -> anyhow::Result<()> {
        let mut props = HashMap::new();
        props.insert("id".to_string(), device_id.to_string());
        props.insert("ver".to_string(), version.to_string());
        let info = ServiceInfo::new(
            SERVICE_TYPE,
            &format!("acessolp-{}", device_id),
            &format!("{}.local.", hostname),
            (),
            port,
            Some(props),
        )?.enable_addr_auto();
        self.daemon.register(info)?;
        Ok(())
    }
    pub fn browse(&self) -> anyhow::Result<mpsc::Receiver<LanPeer>> {
        let receiver = self.daemon.browse(SERVICE_TYPE)?;
        let (tx, rx) = mpsc::channel(32);
        tokio::spawn(async move {
            while let Ok(event) = receiver.recv_async().await {
                if let ServiceEvent::ServiceResolved(info) = event {
                    if let Some(ip) = info.get_addresses().iter().find(|ip| ip.is_ipv4()) {
                        let _ = tx.send(LanPeer {
                            device_id: info.get_property_val_str("id").unwrap_or_default().to_string(),
                            hostname: info.get_hostname().trim_end_matches('.').to_string(),
                            ip: *ip,
                            port: info.get_port(),
                            version: info.get_property_val_str("ver").unwrap_or("0.1.0").to_string(),
                        }).await;
                    }
                }
            }
        });
        Ok(rx)
    }
}
