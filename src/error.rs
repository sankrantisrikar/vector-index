use std::{fmt, io};

#[derive(Debug)]
pub enum Error {
    Config(&'static str),
    Dimension {
        expected: usize,
        got: usize,
    },
    /// NaN, infinite, or too large for a squared distance to stay finite.
    BadComponent {
        position: usize,
        value: f32,
    },
    Full,
    /// The file is not an index, was cut short, or was changed.
    Damaged(&'static str),
    Version(u32),
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Config(what) => write!(f, "invalid setting: {what}"),
            Error::Dimension { expected, got } => {
                write!(f, "the vector has {got} components, the index needs {expected}")
            }
            Error::BadComponent { position, value } => {
                write!(f, "component {position} is {value}; it must be a number between -1e15 and 1e15")
            }
            Error::Full => write!(f, "the index holds the largest number of vectors that an id can name"),
            Error::Damaged(what) => write!(f, "damaged index file: {what}"),
            Error::Version(found) => write!(f, "the file has format version {found}, which this program cannot read"),
            Error::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error)
    }
}
