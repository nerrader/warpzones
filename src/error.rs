use thiserror::Error;

#[derive(Debug, Error)]
pub enum WarpError {
    #[error("user error => {0}")]
    User(String),

    #[error("internal error => {0}")]
    Internal(String),
}
