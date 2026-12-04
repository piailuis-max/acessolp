use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DeviceEntry {
    pub device_id: String,
    pub hostname: String,
    pub group_name: String,
    pub version: String,
    pub online: bool,
    pub public_addr: Option<SocketAddr>,
    pub lan_ips: Vec<String>,
    /// Chave pública da conta proprietária (permite acesso direto sem senha)
    pub owner_account_key: Option<[u8; 32]>,
}

#[derive(Serialize, Deserialize, Debug)]
pub enum SignalingMessage {
    /// Agente anuncia presença e recebe seu IP:Porta público visto pelo servidor (STUN)
    RegisterAgent {
        device_id: String,
        hostname: String,
        version: String,
        lan_ips: Vec<String>,
        owner_account_key: Option<[u8; 32]>,
    },
    /// Resposta do servidor confirmando IP externo do agente
    RegisteredAck {
        observed_public_addr: SocketAddr,
    },
    /// Cliente solicita lista "Meus Computadores" vinculada à sua chave pública de conta
    FetchMyComputers {
        account_pub_key: [u8; 32],
        nonce: u64,
        signature: Vec<u8>,
    },
    /// Retorna computadores agrupados e status online
    MyComputersList(Vec<DeviceEntry>),
    /// Cliente organiza um computador em um grupo (ex: "Servidores", "Filial 01")
    AssignGroup {
        account_pub_key: [u8; 32],
        device_id: String,
        group_name: String,
        signature: Vec<u8>,
    },
    /// Cliente pede conexão com um ID remoto (via Internet/WAN)
    RequestPeerConnection {
        target_device_id: String,
        requester_id: String,
    },
    /// Servidor instrui ambos os lados a dispararem pacotes UDP simultâneos (Hole Punching)
    StartHolePunch {
        peer_id: String,
        peer_public_addr: SocketAddr,
    },
    /// Encaminhamento cifrado (Relay) caso NAT simétrico impeça P2P direto
    RelayPacket {
        target_device_id: String,
        encrypted_quinn_datagram: Vec<u8>,
    },
}
