/// The embedded data could not be decoded. This never happens with the data shipped in the crate (the tests decode all
/// of it); the error exists so a damaged copy shows up as a message instead of a panic.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// A data file is not valid zlib data.
    #[error("the embedded {file} data could not be decompressed")]
    Decompress {
        /// The data file.
        file: &'static str,
    },
    /// A data file is not valid UTF-8.
    #[error("the embedded {file} data is not valid UTF-8")]
    Utf8 {
        /// The data file.
        file: &'static str,
    },
    /// A line of a data file has too few columns or an unreadable number.
    #[error("line {line} of the {file} data is malformed")]
    Malformed {
        /// The data file.
        file: &'static str,
        /// The 1-based line number.
        line: usize,
    },
}

/// A GeoNames city line that [`crate::geonames::parse_city_line`] refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a GeoNames city line: {reason}")]
pub struct ParseError {
    pub(crate) reason: &'static str,
}

impl ParseError {
    /// Why the line was refused.
    #[must_use]
    pub fn reason(&self) -> &'static str {
        self.reason
    }
}

/// `Result` with the crate's [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;
