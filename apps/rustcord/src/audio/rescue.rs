//! Sound files that the usual decoder refuses. Its MP4 reader gives up on a
//! whole file for one odd box (a shop's tags, say), though the sound itself is
//! fine: here only what the sound needs is read, and the rest is let be. What
//! is neither goes to the system's own decoder (see [`by_system`]).

use std::sync::Arc;

/// The boxes in `data`: what each is called and what is in it. One that says
/// it is longer than what is left ends there.
fn boxes(data: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    let mut left = data;
    std::iter::from_fn(move || {
        let head = left.get(..8)?;
        let size = u32::from_be_bytes(head[..4].try_into().ok()?) as usize;
        let (size, start) = match size {
            0 => (left.len(), 8),
            1 => (usize::try_from(u64::from_be_bytes(left.get(8..16)?.try_into().ok()?)).ok()?, 16),
            n => (n, 8),
        };
        let end = size.min(left.len());
        let body = left.get(start..end)?;
        left = &left[end..];
        Some((&head[4..8], body))
    })
}

fn within<'a>(data: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    path.iter().try_fold(data, |d, name| boxes(d).find(|b| b.0 == *name).map(|b| b.1))
}

fn number(data: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// Where each piece of a track's sound is in the file.
fn pieces(table: &[u8]) -> Option<Vec<(usize, usize)>> {
    let sizes = within(table, &[b"stsz"])?;
    let (one, count) = (number(sizes, 4)?, number(sizes, 8)?);
    let size = |i: usize| if one > 0 { Some(one) } else { number(sizes, 12 + i * 4) };
    let runs = within(table, &[b"stsc"])?;
    let runs: Vec<(usize, usize)> = (0..number(runs, 4)?).map_while(|i| Some((number(runs, 8 + i * 12)?, number(runs, 12 + i * 12)?))).collect();
    let wide = within(table, &[b"stco"]).is_none();
    let chunks = within(table, &[if wide { b"co64" } else { b"stco" }])?;
    let (mut all, mut next, mut run) = (Vec::new(), 0, 0);
    for chunk in 0..number(chunks, 4)? {
        let mut at = if wide { usize::try_from(u64::from_be_bytes(chunks.get(8 + chunk * 8..16 + chunk * 8)?.try_into().ok()?)).ok()? } else { number(chunks, 8 + chunk * 4)? };
        while runs.get(run + 1).is_some_and(|r| r.0 <= chunk + 1) {
            run += 1;
        }
        for _ in 0..runs.get(run)?.1 {
            if next == count {
                return Some(all);
            }
            let long = size(next)?;
            all.push((at, long));
            at = at.checked_add(long)?;
            next += 1;
        }
    }
    Some(all)
}

/// How the AAC of a track is made (its AudioSpecificConfig): the profile, the
/// number of its rate, and its channels.
fn aac(entry: &[u8]) -> Option<[u8; 3]> {
    let at = entry.windows(4).position(|w| w == b"esds")? + 8;
    let mut left = entry.get(at..)?;
    // (Descriptors within descriptors: a kind, a length of up to four bytes, and what is in it.)
    loop {
        let kind = *left.first()?;
        let long = left[1..].iter().take(4).take_while(|b| **b & 0x80 != 0).count() + 1;
        left = left.get(1 + long..)?;
        match kind {
            3 => {
                let flags = *left.get(2)?;
                let more = usize::from(flags & 0x80 != 0) * 2 + usize::from(flags & 0x20 != 0) * 2 + if flags & 0x40 != 0 { 1 + usize::from(*left.get(3)?) } else { 0 };
                left = left.get(3 + more..)?;
            }
            // (0x40: AAC; 0x66 to 0x68: that of MPEG-2.)
            4 if matches!(left.first()?, 0x40 | 0x66..=0x68) => left = left.get(13..)?,
            5 => break,
            _ => return None,
        }
    }
    let bits = u16::from_be_bytes(left.get(..2)?.try_into().ok()?);
    let (kind, rate, channels) = ((bits >> 11) as u8, (bits >> 7 & 15) as u8, (bits >> 3 & 15) as u8);
    // (5 and 29 have plain AAC inside, at the rate said first.)
    let kind = if matches!(kind, 5 | 29) { 2 } else { kind };
    ((1..=4).contains(&kind) && rate < 13 && (1..=7).contains(&channels)).then_some([kind - 1, rate, channels])
}

/// The sound of an MP4 or M4A as bare AAC, which needs no tables: every piece
/// says itself how it is made.
pub fn bare_aac(file: &[u8]) -> Option<Vec<u8>> {
    let movie = within(file, &[b"moov"])?;
    boxes(movie).filter(|b| b.0 == b"trak").find_map(|(_, track)| {
        let media = within(track, &[b"mdia"])?;
        if within(media, &[b"hdlr"])?.get(8..12)? != b"soun" {
            return None;
        }
        let table = within(media, &[b"minf", b"stbl"])?;
        let [kind, rate, channels] = aac(within(table, &[b"stsd"])?.get(8..)?)?;
        let mut out = Vec::with_capacity(file.len());
        for (at, long) in pieces(table)? {
            // (A file that was cut off plays as far as it goes.)
            let Some(piece) = at.checked_add(long).and_then(|end| file.get(at..end)) else { break };
            let all = long + 7;
            if long == 0 || all >= 1 << 13 {
                continue;
            }
            out.extend([0xff, 0xf1, kind << 6 | rate << 2 | channels >> 2, (channels & 3) << 6 | (all >> 11) as u8, (all >> 3) as u8, (all << 5) as u8 | 0x1f, 0xfc]);
            out.extend_from_slice(piece);
        }
        (!out.is_empty()).then_some(out)
    })
}

/// What a file is, going by how it starts: to say why it doesn't play.
pub fn kind(file: &[u8]) -> String {
    let has = |name: &[u8]| file.windows(name.len()).take(1 << 20).any(|w| w == name);
    let start = file.get(..file.len().min(64)).unwrap_or_default();
    match start {
        [0x1a, 0x45, 0xdf, 0xa3, ..] => "WebM".into(),
        [_, _, _, _, b'f', b't', b'y', b'p', ..] if has(b"enca") || has(b"drms") => crate::i18n::tr("a protected song").into(),
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "MP4".into(),
        [b'O', b'g', b'g', b'S', ..] => "Ogg".into(),
        [b'I', b'D', b'3', ..] | [0xff, 0xe0..=0xff, ..] => "MP3".into(),
        [0x30, 0x26, 0xb2, 0x75, ..] => "WMA".into(),
        _ if start.iter().copied().find(|b| !b.is_ascii_whitespace()).is_some_and(|b| matches!(b, b'<' | b'{')) => crate::i18n::tr("a web page, not a sound file").into(),
        _ => start.iter().take(8).map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "),
    }
}

/// So much sound is taken at most: a quarter of an hour.
const LONGEST: usize = 15 * 60;

/// The sound of a file as the system reads it (Media Foundation, GStreamer), as
/// a WAV. Takes a second or two: not for the thread that draws.
#[cfg(any(windows, target_os = "linux"))]
pub fn by_system(file: &[u8]) -> Result<Arc<[u8]>, String> {
    let shape = std::cell::Cell::new((0u16, 0u32));
    let mut samples: Vec<u8> = Vec::new();
    let began = std::time::Instant::now();
    let mut last = began;
    crate::video::mp4_audio_stream(crate::video::MediaSrc::Bytes(file), &mut || None, &mut |channels, rate| shape.set((channels, rate)), &mut |_, more| {
        if more.is_empty() {
            // (It waits for a replay at the end: that is all of it then.)
            return last.elapsed().as_millis() < if samples.is_empty() { 8000 } else { 400 };
        }
        last = std::time::Instant::now();
        samples.extend(more.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
        let (channels, rate) = shape.get();
        samples.len() < usize::from(channels) * 2 * rate as usize * LONGEST && began.elapsed().as_secs() < 60
    })?;
    let (channels, rate) = shape.get();
    if samples.is_empty() || channels == 0 || rate == 0 {
        return Err("no sound in it".into());
    }
    let (long, frame) = (samples.len() as u32, channels * 2);
    let mut wav = Vec::with_capacity(samples.len() + 44);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(long + 36).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0");
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * u32::from(frame)).to_le_bytes());
    wav.extend_from_slice(&frame.to_le_bytes());
    wav.extend_from_slice(b"\x10\0data");
    wav.extend_from_slice(&long.to_le_bytes());
    wav.append(&mut samples);
    Ok(wav.into())
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn by_system(_: &[u8]) -> Result<Arc<[u8]>, String> {
    Err("not on this system".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(name: &[u8; 4], inside: &[&[u8]]) -> Vec<u8> {
        let inside = inside.concat();
        [&(inside.len() as u32 + 8).to_be_bytes(), &name[..], &inside].concat()
    }

    fn table(numbers: &[u32]) -> Vec<u8> {
        [0].iter().chain(numbers).flat_map(|n| n.to_be_bytes()).collect()
    }

    /// An M4A with three pieces of "sound" in two chunks, and `tags` in it.
    fn file(tags: &[u8]) -> Vec<u8> {
        let esds = [&[0; 4][..], &[3, 0x80, 0x80, 0x80, 34, 0, 0, 0, 4, 20, 0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 2, 0x12, 0x10]].concat();
        let entry = boxed(b"mp4a", &[&[0; 28], &boxed(b"esds", &[&esds])]);
        // ("moov" comes last: the sound is right after the 16 bytes of "ftyp" and its own head.)
        let stbl = boxed(b"stbl", &[
            &boxed(b"stsd", &[&table(&[1]), &entry]),
            &boxed(b"stsz", &[&table(&[0, 3, 2, 3, 4])]),
            &boxed(b"stsc", &[&table(&[2, 1, 2, 1, 2, 1, 1])]),
            &boxed(b"stco", &[&table(&[2, 24, 30])]),
        ]);
        let hdlr = boxed(b"hdlr", &[&[0; 8], b"soun", &[0; 12]]);
        let trak = boxed(b"trak", &[&boxed(b"mdia", &[&hdlr, &boxed(b"minf", &[&stbl])])]);
        [boxed(b"ftyp", &[b"M4A \0\0\0\0"]), boxed(b"mdat", &[b"aabbb-cccc"]), boxed(b"moov", &[&boxed(b"udta", &[tags]), &trak])].concat()
    }

    #[test]
    fn a_song_is_read_whatever_is_in_its_tags() {
        // (44100 Hz, two channels, AAC-LC.)
        let head = |long: u8| [0xff, 0xf1, 0x50, 0x80, (long + 7) >> 3, (long + 7) << 5 | 0x1f, 0xfc];
        let right = [&head(2)[..], b"aa", &head(3), b"bbb", &head(4), b"cccc"].concat();
        for tags in [&b""[..], b"\0\0\0\0", b"\xff\xff\xff\xffmeta", b"xx", b"\0\0\0\x03meta"] {
            assert_eq!(bare_aac(&file(tags)).as_deref(), Some(&right[..]), "{tags:?}");
        }
        let whole = file(b"");
        for cut in 0..whole.len() {
            // (Never a panic, wherever it ends.)
            let _ = bare_aac(&whole[..cut]);
        }
        assert_eq!((kind(b"<html>"), kind(b"\x1a\x45\xdf\xa3..."), kind(&whole)), (crate::i18n::tr("a web page, not a sound file").to_owned(), "WebM".to_owned(), "MP4".to_owned()));
    }
}
