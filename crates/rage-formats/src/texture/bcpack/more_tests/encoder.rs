//! A rANS encoder for the lane format, so that streams can be built from the symbols they should decode to.

use super::super::Model;

/// The state a lane's piece ends at and below which a byte is fed in.
const LOW: u64 = 1 << 24;

/// The bytes that make a lane decode to `symbols` with the model of `width` and `quality`: the start state
/// (four bytes) and the bytes fed in while decoding, in the order they are read. `None` if the model has no
/// room for one of the symbols.
pub(super) fn payload(symbols: &[u32], width: usize, quality: usize) -> Option<Vec<u8>> {
    let model = Model::get(width, quality)?;
    let mut state = LOW;
    let mut fed = Vec::new();
    for &s in symbols.iter().rev() {
        let band = (u32::BITS - s.leading_zeros()) as usize;
        let mut f = u64::from(*model.freq.get(band)?);
        let first = if band == 0 { 0 } else { 1 << (band - 1) };
        let mut c = u64::from(model.base[band]) + f * u64::from(s - first);
        if c == 0 {
            (f, c) = (f.checked_sub(1)?, 1);
        }
        if f == 0 {
            return None;
        }
        while state >= f << 16 {
            fed.push((state & 0xFF) as u8);
            state >>= 8;
        }
        state = ((state / f) << 16) + state % f + c;
    }
    let mut out = (state as u32).to_be_bytes().to_vec();
    out.extend(fed.iter().rev());
    Some(out)
}

/// The quality whose model codes all `symbols` in the fewest bytes.
pub(super) fn quality_for(symbols: &[u32], width: usize) -> usize {
    (0..16)
        .filter_map(|q| payload(symbols, width, q).map(|p| (p.len(), q)))
        .min()
        .map(|(_, q)| q)
        .expect("a model for these symbols")
}

/// A lane's stream in one piece: header, then `payload`. `delta` is taken off the lane's symbol width.
pub(super) fn piece(payload: &[u8], quality: usize, delta: u8) -> Vec<u8> {
    let mut out = Vec::new();
    if payload.len() <= 256 {
        out.push(quality as u8 | delta << 6);
        out.push((payload.len() - 1) as u8);
    } else {
        let extra = payload.len() - 257;
        out.push(quality as u8 | 1 << 5 | delta << 6);
        out.push((extra & 0xFF) as u8);
        out.push((extra >> 8) as u8);
    }
    out.extend_from_slice(payload);
    out
}

/// A lane's stream cut into pieces at the given byte positions of its payload.
pub(super) fn pieces(payload: &[u8], cuts: &[usize], quality: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut from = 0;
    for &to in cuts.iter().chain(std::iter::once(&payload.len())) {
        out.extend(piece(&payload[from..to], quality, 0));
        from = to;
    }
    out
}

/// The streams of several lanes as the decoder reads them: up to eight bytes per cycle, in lane order, to the
/// lanes that still have some. Right for lanes that need all their bytes before decoding anything.
pub(super) fn interleave(streams: &[Vec<u8>]) -> Vec<u8> {
    let mut at = vec![0; streams.len()];
    let mut out = Vec::new();
    while at.iter().zip(streams).any(|(a, s)| *a < s.len()) {
        let mut budget = 8;
        for (a, s) in at.iter_mut().zip(streams) {
            if *a < s.len() && budget > 0 {
                out.push(s[*a]);
                *a += 1;
                budget -= 1;
            }
        }
    }
    out
}
