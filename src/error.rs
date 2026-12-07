use laravel::errors::Status;

/// A rejected audit event.
#[derive(Debug, thiserror::Error, Status)]
pub enum Error {
    #[error("Attribute change snapshots must serialize to JSON objects.")]
    #[status(500)]
    InvalidChanges,

    #[error("An audit identity must have a non-empty type and ID.")]
    #[status(500)]
    InvalidIdentity,
}
