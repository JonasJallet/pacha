#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "AppKit is reached only from here")]
mod macos;
#[cfg(unix)]
#[expect(unsafe_code, reason = "the C library is reached only from here")]
mod unix;
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the Win32 C interface is reached only from here"
)]
mod windows;
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) mod x11;

#[cfg(target_os = "macos")]
pub(crate) use macos::{screen_edges, settle, settle_windows};
#[cfg(unix)]
pub(crate) use unix::{leave_session, map_file};
#[cfg(windows)]
pub(crate) use windows::{Speaker, attach_console, settle, work_area};

#[cfg(not(windows))]
pub(crate) fn attach_console() {}

#[cfg(not(unix))]
pub(crate) fn leave_session(_command: &mut std::process::Command) {}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn settle(_window: &winit::window::Window) {}

#[cfg(any(windows, test))]
fn chunk(bytes: &[u8]) -> Option<(&[u8; 4], &[u8], &[u8])> {
    let (name, rest) = bytes.split_first_chunk::<4>()?;
    let (size, rest) = rest.split_first_chunk::<4>()?;
    let size = usize::try_from(u32::from_le_bytes(*size)).ok()?;
    let (body, after) = rest.split_at_checked(size)?;
    Some((name, body, after.get(size % 2..)?))
}

#[cfg(any(windows, test))]
fn whole_wav(bytes: &[u8]) -> bool {
    let Some((b"RIFF", riff, _)) = chunk(bytes) else {
        return false;
    };
    let Some(mut rest) = riff.strip_prefix(b"WAVE") else {
        return false;
    };
    let (mut format, mut data) = (false, false);
    while !rest.is_empty() {
        let Some((name, body, after)) = chunk(rest) else {
            return false;
        };
        match name {
            b"fmt " => {
                if body.len() < 16 || !body.starts_with(&[1, 0]) {
                    return false;
                }
                format = true;
            }
            b"data" => data = true,
            _ => {}
        }
        rest = after;
    }
    format && data
}

#[cfg(test)]
mod tests {
    use super::whole_wav;
    use pacha_desk::sound::{SOUNDS, scaled};

    const PCM: [u8; 16] = [1, 0, 1, 0, 0x22, 0x56, 0, 0, 0x44, 0xAC, 0, 0, 2, 0, 16, 0];

    fn part(name: &[u8], body: &[u8]) -> Vec<u8> {
        let size = u32::try_from(body.len()).unwrap().to_le_bytes();
        [name, &size, body].concat()
    }

    fn wav(parts: &[Vec<u8>]) -> Vec<u8> {
        part(b"RIFF", &[b"WAVE".to_vec(), parts.concat()].concat())
    }

    #[test]
    fn only_a_whole_wav_file_is_given_to_windows() {
        for (name, bytes) in SOUNDS {
            for volume in [0, 50, 100] {
                assert!(whole_wav(&scaled(bytes, volume)), "{name} at {volume}");
            }
        }

        let format = part(b"fmt ", &PCM);
        let data = part(b"data", &[7; 4]);
        let good = wav(&[format.clone(), data.clone()]);
        assert!(whole_wav(&good), "the file the refused ones are made from");
        let padded = [part(b"LIST", &[7; 3]), vec![0]].concat();
        assert!(
            whole_wav(&wav(&[format.clone(), padded, data.clone()])),
            "an odd part and its padding are stepped over"
        );

        let larger = |at: usize, by: u8| {
            let mut bytes = good.clone();
            bytes[at] += by;
            bytes
        };
        let refused = [
            ("nothing", Vec::new()),
            ("one byte short", good[..good.len() - 1].to_vec()),
            ("a RIFF size one too large", larger(4, 1)),
            ("a RIFF size two too large", larger(4, 2)),
            ("a data size one too large", larger(40, 1)),
            ("a data size two too large", larger(40, 2)),
            ("no format", wav(std::slice::from_ref(&data))),
            ("no data", wav(std::slice::from_ref(&format))),
            ("not RIFF", part(b"RIFX", &good[8..])),
            ("not WAVE", part(b"RIFF", &[b"AVI ", &good[12..]].concat())),
            (
                "a format cut short",
                wav(&[part(b"fmt ", &PCM[..14]), data.clone()]),
            ),
            (
                "a format other than PCM",
                wav(&[part(b"fmt ", &[&[2], &PCM[1..]].concat()), data.clone()]),
            ),
            (
                "an odd part without its padding",
                wav(&[format.clone(), part(b"data", &[7; 3])]),
            ),
            (
                "a part cut in its header",
                wav(&[format.clone(), data.clone(), b"LIST".to_vec()]),
            ),
        ];
        let accepted: Vec<&str> = refused
            .iter()
            .filter(|(_, bytes)| whole_wav(bytes))
            .map(|(what, _)| *what)
            .collect();
        assert_eq!(accepted, Vec::<&str>::new(), "accepted, to be refused");
    }
}
