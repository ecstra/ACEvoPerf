//! How the commands that read a session say what they found.

use std::io::{self, Write};

use crate::figures::Apart;
use crate::session::SessionError;

/// One line of a report, a name and what there is to say of it.
pub fn line(out: &mut dyn Write, name: &str, says: &str) -> io::Result<()> {
    writeln!(out, "  {name:<24}{says}")
}

/// What was read, or none and a line that says so where the session has no
/// such file.
pub fn if_there<T>(
    read: Result<T, SessionError>,
    out: &mut dyn Write,
) -> Result<Option<T>, SessionError> {
    match read {
        Err(SessionError::Read { path, source }) if source.kind() == io::ErrorKind::NotFound => {
            let file = path.file_name().unwrap_or_default().to_string_lossy();
            writeln!(
                out,
                "the session has no {file}, so what it tells is left out"
            )?;
            Ok(None)
        }
        read => read.map(Some),
    }
}

/// `+0.15 give or take 0.08, more in 20 of 31`.
pub fn apart(apart: &Apart) -> String {
    let Apart {
        pairs,
        mean,
        give_or_take,
        higher,
    } = apart;
    format!("{mean:+.2} give or take {give_or_take:.2}, more in {higher} of {pairs}")
}

/// A share as so many of a hundred.
pub fn of_100(share: f64) -> String {
    format!("{:.0} of 100", share * 100.0)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_missing_file_is_said_and_any_other_fault_ends_the_command() {
        let fault = |kind| SessionError::Read {
            path: PathBuf::from("logs/one/gpu_steps.csv"),
            source: io::Error::from(kind),
        };
        let mut out = Vec::new();
        let read = if_there::<u32>(Err(fault(io::ErrorKind::NotFound)), &mut out);
        assert_eq!(read.unwrap(), None);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "the session has no gpu_steps.csv, so what it tells is left out\n"
        );
        let denied = Err(fault(io::ErrorKind::PermissionDenied));
        assert!(if_there::<u32>(denied, &mut Vec::new()).is_err());
        assert_eq!(if_there(Ok(5), &mut Vec::new()).unwrap(), Some(5));
    }

    #[test]
    fn a_difference_says_how_sure_it_is() {
        let difference = Apart::of(&[1.0, -0.5, 0.25]).unwrap();
        assert_eq!(
            apart(&difference),
            "+0.25 give or take 0.43, more in 2 of 3"
        );
        assert_eq!(of_100(0.256), "26 of 100");
    }
}
