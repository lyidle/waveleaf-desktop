//! A partially downloaded track can keep the original duration and seek table.
//! Only inspect packets if the table points beyond the end of this file.
//! No audio is rewritten and no samples have to be decoded to count frames.
use std::{
    fs::File,
    io::{BufReader, Read, Seek},
    path::Path,
};
use symphonia_bundle_flac::FlacReader;
use symphonia_core::{formats::FormatReader, io::MediaSourceStream};

fn past_end(mut input: impl Read + Seek, size: u64) -> Option<bool> {
    let mut header = [0u8; 4];
    input.read_exact(&mut header).ok()?;
    if &header != b"fLaC" {
        return None;
    }
    let mut last_offset = None;
    for _ in 0..128 {
        input.read_exact(&mut header).ok()?;
        let len = u32::from_be_bytes([0, header[1], header[2], header[3]]);
        if header[0] & 0x7f == 3 && len.is_multiple_of(18) {
            for _ in 0..len / 18 {
                let mut point = [0u8; 18];
                input.read_exact(&mut point).ok()?;
                // An all-ones sample number is a reserved placeholder.
                if point[..8] != [0xff; 8] {
                    last_offset = Some(u64::from_be_bytes(point[8..16].try_into().ok()?));
                }
            }
        } else {
            input.seek_relative(i64::from(len)).ok()?;
        }
        if header[0] & 0x80 != 0 {
            let start = input.stream_position().ok()?;
            return Some(last_offset.is_some_and(|offset| start.saturating_add(offset) >= size));
        }
    }
    None
}

fn mp3_audio_start(mut input: impl Read + Seek, size: u64) -> Option<u64> {
    // ID3v2 has a sync-safe length. Read just the first MPEG frame header
    // and the optional Xing / Info or VBRI byte count, never the artwork.
    let mut id = [0; 10];
    input.read_exact(&mut id).ok()?;
    let offset = if &id[..3] == b"ID3" {
        if id[6..].iter().any(|b| b & 0x80 != 0) {
            return None;
        }
        let len = id[6..].iter().fold(0u64, |n, &b| (n << 7) | u64::from(b));
        len + 10
            + if id[3] == 4 && id[5] & 0x10 != 0 {
                10
            } else {
                0
            }
    } else {
        0
    };
    input.seek(std::io::SeekFrom::Start(offset)).ok()?;
    let mut header = [0; 64];
    input.read_exact(&mut header).ok()?;
    if header[0] != 0xff || header[1] & 0xe0 != 0xe0 {
        return None;
    }
    let word = |at| u32::from_be_bytes(header[at..at + 4].try_into().unwrap());
    let bytes = if &header[36..40] == b"VBRI" {
        word(46)
    } else {
        let tag = [13usize, 21, 36]
            .into_iter()
            .find(|&at| matches!(&header[at..at + 4], b"Xing" | b"Info"))?;
        let flags = word(tag + 4);
        if flags & 2 == 0 {
            return None;
        }
        word(tag + if flags & 1 == 0 { 8 } else { 12 })
    };
    // Allow for encoder padding and an extra seek frame at either end.
    (offset + u64::from(bytes) > size.saturating_add(4096)).then_some(offset)
}

fn packet_duration<F: FormatReader>(file: File, rate: u32) -> Option<u64> {
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut reader = F::try_new(stream, &Default::default()).ok()?;
    let mut end = 0u64;
    while let Ok(packet) = reader.next_packet() {
        end = packet.ts().saturating_add(packet.dur());
    }
    Some(end.saturating_mul(1000) / u64::from(rate))
}

pub(crate) fn available_ms(path: &Path, size: u64, rate: u32) -> Option<u64> {
    let ext = path.extension()?;
    let flac = ext.eq_ignore_ascii_case("flac");
    if rate == 0 || (!flac && !ext.eq_ignore_ascii_case("mp3")) {
        return None;
    }
    let mut file = File::open(path).ok()?;
    if flac {
        if !past_end(BufReader::new(&mut file), size)? {
            return None;
        }
        file.rewind().ok()?;
        packet_duration::<FlacReader>(file, rate)
    } else {
        let offset = mp3_audio_start(BufReader::new(&mut file), size)?;
        file.seek(std::io::SeekFrom::Start(offset)).ok()?;
        packet_duration::<symphonia_bundle_mp3::MpaReader>(file, rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    #[test]
    fn ignores_small_mp3_padding_differences_and_skips_the_id3_tag() {
        let mut bytes = b"ID3\x03\0\0\0\0\x01\x05".to_vec();
        bytes.extend([0u8; 133]);
        let mut first = [0u8; 64];
        first[..2].copy_from_slice(&[0xff, 0xfb]);
        first[36..40].copy_from_slice(b"Info");
        first[43] = 3;
        first[48..52].copy_from_slice(&100000u32.to_be_bytes());
        bytes.extend(first);
        assert_eq!(mp3_audio_start(Cursor::new(&bytes), 99999), None);
        assert_eq!(mp3_audio_start(Cursor::new(&bytes), 8900), Some(143));
        assert_eq!(mp3_audio_start(Cursor::new(&bytes[..7]), 7), None);
    }
    #[test]
    fn checks_offsets_relative_to_audio_and_ignores_placeholder() {
        let mut bytes = b"fLaC\x03\x00\x00\x24".to_vec();
        bytes.extend(1024u64.to_be_bytes());
        bytes.extend(500u64.to_be_bytes());
        bytes.extend(1024u16.to_be_bytes());
        bytes.extend([0xff; 18]);
        bytes.extend(*b"\x81\x00\x00\x10");
        bytes.extend([0; 16]);
        let offset = bytes.len() as u64 + 500;
        assert_eq!(past_end(Cursor::new(&bytes), offset), Some(true));
        assert_eq!(past_end(Cursor::new(&bytes), offset + 1), Some(false));
        assert_eq!(past_end(Cursor::new(&bytes[..12]), 12), None);
    }
}
