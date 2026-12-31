use std::fmt;

#[derive(Debug)]
pub enum CausonError {
    Io(std::io::Error),
    Data(String),
    Usage(String),
}

impl CausonError {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Io(_) | Self::Data(_) => 1,
            Self::Usage(_) => 2,
        }
    }
}

fn single_line(message: &str) -> String {
    message.lines().collect::<Vec<_>>().join(" ")
}

impl fmt::Display for CausonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "io error: {}", single_line(&error.to_string())),
            Self::Data(message) => write!(f, "data error: {}", single_line(message)),
            Self::Usage(message) => write!(f, "usage error: {}", single_line(message)),
        }
    }
}

impl std::error::Error for CausonError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Data(_) | Self::Usage(_) => None,
        }
    }
}

impl From<std::io::Error> for CausonError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
