use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;

pub struct DeviceIdentity {
    pub signing_key: SigningKey,
    pub verifying_key: VerifyingKey,
    pub device_id: String,
}

impl DeviceIdentity {
    pub fn generate() -> Self {
        let mut csprng = OsRng;
        let signing_key = SigningKey::generate(&mut csprng);
        let verifying_key = signing_key.verifying_key();
        let device_id = bs58::encode(&verifying_key.as_bytes()[..8]).into_string();
        Self { signing_key, verifying_key, device_id }
    }
    pub fn sign_challenge(&self, challenge: &[u8]) -> Vec<u8> {
        self.signing_key.sign(challenge).to_vec()
    }
    pub fn verify_peer(pub_key_bytes: &[u8; 32], challenge: &[u8], sig_bytes: &[u8]) -> bool {
        let Ok(vk) = VerifyingKey::from_bytes(pub_key_bytes) else { return false };
        let Ok(sig) = Signature::from_slice(sig_bytes) else { return false };
        vk.verify(challenge, &sig).is_ok()
    }
}
