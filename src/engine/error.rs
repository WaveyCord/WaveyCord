//! Typed errors for binary inspection, patch resolution, and hook installation.
use std::fmt;

/// A structured failure in the binary-patching engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    UnsupportedPlatform,
    NotFound(String),
    Ambiguous {
        what: String,
        count: usize,
    },
    AbiMismatch {
        what: String,
        expected: String,
        actual: String,
    },
    Patch {
        name: &'static str,
        message: String,
    },
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPlatform => f.write_str(super::UNSUPPORTED),
            Self::NotFound(what) => write!(f, "{what} not found"),
            Self::Ambiguous { what, count } => {
                write!(f, "{what} is ambiguous ({count} candidates)")
            }
            Self::AbiMismatch {
                what,
                expected,
                actual,
            } => write!(
                f,
                "{what} ABI mismatch: expected {expected}, found {actual}"
            ),
            Self::Patch { name, message } => write!(f, "{name}: {message}"),
            Self::Other(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

impl From<String> for Error {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}

impl From<&str> for Error {
    fn from(message: &str) -> Self {
        Self::Other(message.to_owned())
    }
}

impl From<Error> for String {
    fn from(error: Error) -> Self {
        error.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn formats_structured_errors_consistently() {
        assert_eq!(Error::NotFound("foo".into()).to_string(), "foo not found");
        assert_eq!(
            Error::Ambiguous {
                what: "bar".into(),
                count: 3
            }
            .to_string(),
            "bar is ambiguous (3 candidates)"
        );
        assert_eq!(
            Error::AbiMismatch {
                what: "SCROLL".into(),
                expected: "2 stack args".into(),
                actual: "0 stack args".into(),
            }
            .to_string(),
            "SCROLL ABI mismatch: expected 2 stack args, found 0 stack args"
        );
    }
}
