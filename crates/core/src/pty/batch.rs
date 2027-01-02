//! Batching terminal output so the interface gets a few messages per frame
//! instead of one per read.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// Largest message sent to the interface.
pub const MAX_BATCH: usize = 16 * 1024;
/// Longest a byte waits before being sent (about half a frame at 60 Hz).
pub const MAX_DELAY: Duration = Duration::from_millis(8);

/// Forwards `chunks` to `emit` in batches of at most `max_bytes`, sent no later
/// than `max_delay` after their first byte arrived. Returns once the sender
/// disconnects, after emitting what is left.
pub fn forward(
    chunks: Receiver<Vec<u8>>,
    max_bytes: usize,
    max_delay: Duration,
    mut emit: impl FnMut(Vec<u8>),
) {
    let mut batch: Vec<u8> = Vec::with_capacity(max_bytes);
    let mut started: Option<Instant> = None;
    loop {
        let next = match started {
            None => chunks.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(first) => match (first + max_delay).checked_duration_since(Instant::now()) {
                Some(left) if !left.is_zero() => chunks.recv_timeout(left),
                _ => Err(RecvTimeoutError::Timeout),
            },
        };
        match next {
            Ok(chunk) => {
                started.get_or_insert_with(Instant::now);
                batch.extend_from_slice(&chunk);
                while batch.len() >= max_bytes {
                    let rest = batch.split_off(max_bytes);
                    emit(std::mem::replace(&mut batch, rest));
                }
                if batch.is_empty() {
                    started = None;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if !batch.is_empty() {
                    emit(std::mem::take(&mut batch));
                }
                started = None;
            }
            Err(RecvTimeoutError::Disconnected) => {
                if !batch.is_empty() {
                    emit(batch);
                }
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::thread;

    fn collect(chunks: Vec<Vec<u8>>, gap: Duration) -> Vec<Vec<u8>> {
        let (tx, rx) = mpsc::channel();
        let sender = thread::spawn(move || {
            for chunk in chunks {
                tx.send(chunk).unwrap();
                thread::sleep(gap);
            }
        });
        let mut out = Vec::new();
        forward(rx, MAX_BATCH, MAX_DELAY, |batch| out.push(batch));
        sender.join().unwrap();
        out
    }

    #[test]
    fn small_chunks_within_the_delay_coalesce() {
        let out = collect(
            vec![b"ab".to_vec(), b"cd".to_vec(), b"ef".to_vec()],
            Duration::ZERO,
        );
        assert_eq!(out, vec![b"abcdef".to_vec()]);
    }

    #[test]
    fn batch_flushes_at_max_bytes_and_splits_large_chunks() {
        let out = collect(vec![vec![b'x'; 40_000]], Duration::ZERO);
        let sizes: Vec<usize> = out.iter().map(Vec::len).collect();
        assert_eq!(sizes, [16_384, 16_384, 7_232]);
    }

    #[test]
    fn remainder_is_flushed_when_the_sender_disconnects() {
        let out = collect(vec![b"fin".to_vec()], Duration::ZERO);
        assert_eq!(out, vec![b"fin".to_vec()]);
    }

    #[test]
    fn a_slow_trickle_is_flushed_after_the_delay() {
        let (tx, rx) = mpsc::channel();
        let (flushed, batches) = mpsc::channel();
        let forwarder = thread::spawn(move || {
            forward(rx, MAX_BATCH, MAX_DELAY, |batch| {
                flushed.send(batch).unwrap()
            })
        });
        // The next byte is sent only once the previous one came out, with the
        // sender still connected: only the delay can have flushed it.
        for byte in [b"a", b"b"] {
            tx.send(byte.to_vec()).unwrap();
            let batch = batches.recv_timeout(Duration::from_secs(5));
            assert_eq!(batch, Ok(byte.to_vec()));
        }
        drop(tx);
        forwarder.join().unwrap();
    }
}
