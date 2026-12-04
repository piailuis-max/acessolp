use serde::{Deserialize, Serialize};
use spake2::{Ed25519Group, Identity, Password, Spake2};

#[derive(Serialize, Deserialize, Debug)]
pub enum AuthRequest {
    PasswordPake { client_id: String, pake_msg: Vec<u8> },
    AccountKey { account_pub_key: [u8; 32], timestamp_nonce: u64, signature: Vec<u8> },
}

#[derive(Serialize, Deserialize, Debug)]
pub enum AuthResponse {
    PakeChallenge { pake_msg: Vec<u8>, key_confirmation: Vec<u8> },
    Approved { session_token: [u8; 32] },
    Rejected(String),
}

pub fn start_client_pake(password: &str) -> (Spake2<Ed25519Group>, Vec<u8>) {
    Spake2::<Ed25519Group>::start_a(&Password::new(password.as_bytes()), &Identity::new(b"acessolp-client"), &Identity::new(b"acessolp-host"))
}

pub fn start_host_pake(password: &str) -> (Spake2<Ed25519Group>, Vec<u8>) {
    Spake2::<Ed25519Group>::start_b(&Password::new(password.as_bytes()), &Identity::new(b"acessolp-client"), &Identity::new(b"acessolp-host"))
}
