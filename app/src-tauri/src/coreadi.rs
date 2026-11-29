//! CoreADI machine interface implemented by the emulated macOS CoreADI
//! backend (`macadi.rs`) and test doubles.

pub const NOT_PROVISIONED: i32 = -45061;

/// CoreADI status code. Only the numeric code is kept; it identifies no account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdiError(pub i32);

impl std::fmt::Display for AdiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CoreADI {}", self.0)
    }
}

impl std::error::Error for AdiError {}

/// Operations required by the built-in Anisette provider; tests substitute a fake.
pub trait Machine: Send {
    fn set_host_uuid(&self, _uuid: [u8; 16]) {}
    fn is_provisioned(&self) -> Result<bool, AdiError>;
    fn erase(&self) -> Result<(), AdiError>;
    /// Returns the client provisioning message and the open session number.
    fn start_provisioning(&self, spim: &[u8]) -> Result<(Vec<u8>, u32), AdiError>;
    fn end_provisioning(&self, session: u32, ptm: &[u8], tk: &[u8]) -> Result<(), AdiError>;
    fn destroy_session(&self, session: u32) -> Result<(), AdiError>;
    fn set_routing(&self, routing: u64) -> Result<(), AdiError>;
    fn routing(&self) -> Result<u64, AdiError>;
    /// Returns `(machine_id, one_time_password)` as raw bytes.
    fn request_otp(&self) -> Result<(Vec<u8>, Vec<u8>), AdiError>;
    /// Returns `(machine_id, sync_response_message)` for a server resync demand.
    fn synchronize(&self, sim: &[u8]) -> Result<(Vec<u8>, Vec<u8>), AdiError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_display_keeps_only_numeric_code() {
        assert_eq!(AdiError(NOT_PROVISIONED).to_string(), "CoreADI -45061");
    }
}
