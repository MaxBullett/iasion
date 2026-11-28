//! Access context: login identities, who a signed-in request is, and the first setup
//! gate (ADR-0024, ADR-0032). See `SPEC.md`.

#[cfg(feature = "postgres")]
mod pg;

use iasion_shared_kernel::{MemberId, Version};

/// A login identity as currently known (ADR-0024, ADR-0026).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginIdentity {
    /// Trimmed and lowercased (ADR-0037, decision 8).
    pub email: String,
    pub member: MemberId,
    pub version: Version,
}
