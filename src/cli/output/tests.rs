use super::*;
use std::io::ErrorKind::{BrokenPipe, Other};

#[derive(Default)]
struct Sink {
    bytes: Vec<u8>,
    fail_after: Option<(usize, io::ErrorKind)>,
    flush_error: Option<io::ErrorKind>,
    flushes: usize,
}

impl Write for Sink {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if let Some((limit, kind)) = self.fail_after
            && self.bytes.len() == limit
        {
            return Err(kind.into());
        }
        let n = data.len().min(1);
        self.bytes.extend_from_slice(&data[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.flushes += 1;
        self.flush_error.map_or(Ok(()), |kind| Err(kind.into()))
    }
}

fn deliver(out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    finish(
        write_output(out, |w| {
            writeln!(w, "first")?;
            writeln!(w, "second")
        }),
        err,
    )
}

#[test]
fn short_writes_and_write_zero() {
    let mut out = Sink::default();
    let mut err = Vec::new();
    assert_eq!(deliver(&mut out, &mut err), 0);
    assert_eq!(out.bytes, b"first\nsecond\n");
    assert_eq!(out.flushes, 1);
    assert!(err.is_empty());
    assert_eq!(deliver(&mut &mut [][..], &mut err), 1);
    assert!(err.starts_with(b"dx: failed to write stdout: "));
}

#[test]
fn first_write_or_flush_error_decides_status_and_diagnostic() {
    for (kind, other) in [(BrokenPipe, Other), (Other, BrokenPipe)] {
        for limit in [Some(0), Some(3), None] {
            let mut out = Sink {
                fail_after: limit.map(|n| (n, kind)),
                flush_error: Some(if limit.is_some() { other } else { kind }),
                ..Sink::default()
            };
            let mut err = Vec::new();
            assert_eq!(deliver(&mut out, &mut err), 1);
            assert_eq!(out.bytes, &b"first\nsecond\n"[..limit.unwrap_or(13)]);
            assert_eq!(out.flushes, usize::from(limit.is_none()));
            if kind == BrokenPipe {
                assert!(err.is_empty());
            } else {
                assert!(err.starts_with(b"dx: failed to write stdout: "));
                assert_eq!(String::from_utf8(err).unwrap().lines().count(), 1);
            }
        }
    }
    assert_eq!(deliver(&mut &mut [][..], &mut &mut [][..]), 1);
}
