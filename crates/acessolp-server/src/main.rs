use acessolp_core::identity::DeviceIdentity;
use acessolp_core::rendezvous::{DeviceEntry, SignalingMessage};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::RwLock;

#[derive(Serialize, Deserialize, Default)]
struct ServerDatabase {
    devices: HashMap<String, DeviceEntry>,
}

struct ServerState {
    db: RwLock<ServerDatabase>,
    udp_peers: RwLock<HashMap<String, SocketAddr>>,
    db_path: String,
}

impl ServerState {
    fn load(path: &str) -> Arc<Self> {
        let db = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Arc::new(Self {
            db: RwLock::new(db),
            udp_peers: RwLock::new(HashMap::new()),
            db_path: path.to_string(),
        })
    }

    async fn save(&self) {
        let db = self.db.read().await;
        if let Ok(json) = serde_json::to_string_pretty(&*db) {
            let _ = tokio::fs::write(&self.db_path, json).await;
        }
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let state = ServerState::load("acessolp_state.json");

    tracing::info!("=== AcessoLP Rendezvous & Relay Server ===");
    tracing::info!("UDP (STUN / Hole Punching / Relay): 0.0.0.0:45891");
    tracing::info!("TCP (Contas / Meus Computadores):     0.0.0.0:45892");

    let udp_state = state.clone();
    let udp_task = tokio::spawn(async move {
        let _ = run_udp_rendezvous("0.0.0.0:45891", udp_state).await;
    });

    let tcp_listener = TcpListener::bind("0.0.0.0:45892").await?;
    while let Ok((socket, addr)) = tcp_listener.accept().await {
        let st = state.clone();
        tokio::spawn(async move {
            let _ = handle_tcp_client(socket, addr, st).await;
        });
    }

    udp_task.await?;
    Ok(())
}

/// Coordena descoberta de IP público (STUN), UDP Hole Punching e Relay criptografado
async fn run_udp_rendezvous(bind: &str, state: Arc<ServerState>) -> anyhow::Result<()> {
    let sock = UdpSocket::bind(bind).await?;
    let mut buf = vec![0u8; 65535];

    loop {
        let (len, src_addr) = sock.recv_from(&mut buf).await?;
        let Ok(msg) = bincode::deserialize::<SignalingMessage>(&buf[..len]) else {
            continue;
        };

        match msg {
            SignalingMessage::RegisterAgent { device_id, .. } => {
                state.udp_peers.write().await.insert(device_id, src_addr);
                let ack = SignalingMessage::RegisteredAck {
                    observed_public_addr: src_addr,
                };
                if let Ok(bytes) = bincode::serialize(&ack) {
                    let _ = sock.send_to(&bytes, src_addr).await;
                }
            }
            SignalingMessage::RequestPeerConnection {
                target_device_id,
                requester_id,
            } => {
                let peers = state.udp_peers.read().await;
                if let Some(&target_addr) = peers.get(&target_device_id) {
                    // Envia coordenadas simultaneamente para ambos furarem o NAT (Hole Punching)
                    let to_target = bincode::serialize(&SignalingMessage::StartHolePunch {
                        peer_id: requester_id,
                        peer_public_addr: src_addr,
                    })?;
                    let to_requester = bincode::serialize(&SignalingMessage::StartHolePunch {
                        peer_id: target_device_id,
                        peer_public_addr: target_addr,
                    })?;
                    let _ = sock.send_to(&to_target, target_addr).await;
                    let _ = sock.send_to(&to_requester, src_addr).await;
                }
            }
            SignalingMessage::RelayPacket {
                target_device_id,
                encrypted_quinn_datagram,
            } => {
                // Encaminha pacotes QUIC já cifrados ponta-a-ponta caso o P2P direto seja bloqueado
                if let Some(&target_addr) = state.udp_peers.read().await.get(&target_device_id) {
                    let _ = sock.send_to(&encrypted_quinn_datagram, target_addr).await;
                }
            }
            _ => {}
        }
    }
}

/// Gerencia contas, grupos em "Meus Computadores" e registro de dispositivos
async fn handle_tcp_client(
    mut socket: TcpStream,
    peer_addr: SocketAddr,
    state: Arc<ServerState>,
) -> anyhow::Result<()> {
    let mut len_buf = [0u8; 4];
    socket.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > 65536 {
        anyhow::bail!("Mensagem excede limite");
    }

    let mut data = vec![0u8; len];
    socket.read_exact(&mut data).await?;
    let msg: SignalingMessage = bincode::deserialize(&data)?;

    match msg {
        SignalingMessage::RegisterAgent {
            device_id,
            hostname,
            version,
            lan_ips,
            owner_account_key,
        } => {
            {
                let mut db = state.db.write().await;
                let existing_group = db
                    .devices
                    .get(&device_id)
                    .map(|d| d.group_name.clone())
                    .unwrap_or_else(|| "Geral".to_string());

                db.devices.insert(
                    device_id.clone(),
                    DeviceEntry {
                        device_id,
                        hostname,
                        group_name: existing_group,
                        version,
                        online: true,
                        public_addr: Some(peer_addr),
                        lan_ips,
                        owner_account_key,
                    },
                );
            }
            state.save().await;
            let resp = bincode::serialize(&SignalingMessage::RegisteredAck {
                observed_public_addr: peer_addr,
            })?;
            socket.write_all(&(resp.len() as u32).to_be_bytes()).await?;
            socket.write_all(&resp).await?;
        }

        SignalingMessage::FetchMyComputers {
            account_pub_key,
            nonce,
            signature,
        } => {
            // Valida assinatura Ed25519 da conta antes de revelar os computadores vinculados
            if !DeviceIdentity::verify_peer(&account_pub_key, &nonce.to_be_bytes(), &signature) {
                anyhow::bail!("Assinatura de conta inválida");
            }

            let list: Vec<DeviceEntry> = state
                .db
                .read()
                .await
                .devices
                .values()
                .filter(|d| d.owner_account_key == Some(account_pub_key))
                .cloned()
                .collect();

            let resp = bincode::serialize(&SignalingMessage::MyComputersList(list))?;
            socket.write_all(&(resp.len() as u32).to_be_bytes()).await?;
            socket.write_all(&resp).await?;
        }

        SignalingMessage::AssignGroup {
            account_pub_key,
            device_id,
            group_name,
            signature,
        } => {
            let mut signed_data = device_id.as_bytes().to_vec();
            signed_data.extend_from_slice(group_name.as_bytes());
            if !DeviceIdentity::verify_peer(&account_pub_key, &signed_data, &signature) {
                anyhow::bail!("Assinatura inválida para alterar grupo");
            }

            {
                let mut db = state.db.write().await;
                if let Some(dev) = db.devices.get_mut(&device_id) {
                    if dev.owner_account_key == Some(account_pub_key) {
                        dev.group_name = group_name;
                    }
                }
            }
            state.save().await;
        }
        _ => {}
    }

    Ok(())
}
