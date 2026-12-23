use super::{PACKAGE, Release, request};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};
use zip::ZipArchive;

pub const MAX_DOWNLOAD: u64 = 32 * 1024 * 1024;
const MAX_EXE: u64 = 64 * 1024 * 1024;
const DAMAGED: &str = "Invalid Windows ZIP";
const FAILED: &str = "Download failed";

fn asset_url(url: &str) -> bool {
    url.starts_with("https://release-assets.githubusercontent.com/")
        || url.starts_with("https://objects.githubusercontent.com/")
}

pub fn download(
    release: &Release,
    progress: impl FnMut(u8) -> bool,
) -> Result<Vec<u8>, &'static str> {
    // Construct the tag URL locally. Only trust GitHub's HTTPS asset hosts on redirect.
    let url = format!(
        "{}/releases/download/v{}/{PACKAGE}",
        env!("CARGO_PKG_REPOSITORY"),
        release.version
    );
    let mut response = request(&url)
        .with_timeout(30)
        .send_lazy()
        .map_err(|_| FAILED)?;
    if matches!(response.status_code, 301 | 302 | 303 | 307 | 308) {
        let location = response
            .headers
            .get("location")
            .filter(|url| asset_url(url))
            .ok_or(FAILED)?;
        response = request(location)
            .with_timeout(120)
            .send_lazy()
            .map_err(|_| FAILED)?;
    }
    if response.status_code != 200 {
        return Err(FAILED);
    }
    verify(response, release, progress)
}

fn verify(
    mut reader: impl Read,
    release: &Release,
    mut progress: impl FnMut(u8) -> bool,
) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::with_capacity(release.size as usize);
    let mut buf = [0u8; 64 * 1024];
    let mut last = 0;
    loop {
        let n = reader.read(&mut buf).map_err(|_| FAILED)?;
        if n == 0 {
            break;
        }
        if bytes.len() + n > release.size as usize {
            return Err("Wrong download size");
        }
        bytes.extend_from_slice(&buf[..n]);
        let percent = (bytes.len() as u64 * 100 / release.size) as u8;
        if percent > last && !progress(percent) {
            return Err("Cancelled");
        }
        last = percent;
    }
    if bytes.len() as u64 != release.size {
        return Err("Incomplete download");
    }
    if Sha256::digest(&bytes).as_slice() != release.sha256 {
        return Err("Checksum mismatch");
    }
    extract(&bytes)
}

fn extract(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    // Never turn archive paths into filesystem paths. Only the root executable is installed.
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| DAMAGED)?;
    let file = zip.by_name("living-room.exe").map_err(|_| DAMAGED)?;
    let size = file.size();
    if !file.is_file() || !(1..=MAX_EXE).contains(&size) {
        return Err(DAMAGED);
    }
    let mut exe = Vec::with_capacity(size as usize);
    file.take(size + 1)
        .read_to_end(&mut exe)
        .map_err(|_| DAMAGED)?;
    if exe.len() as u64 != size || !exe.starts_with(b"MZ") {
        return Err(DAMAGED);
    }
    // Check the PE signature and AMD64 machine type before touching the installed copy.
    let offset = exe.get(60..64).ok_or(DAMAGED)?;
    let pe = u32::from_le_bytes(offset.try_into().unwrap()) as usize;
    if !exe
        .get(pe..)
        .is_some_and(|header| header.starts_with(b"PE\0\0\x64\x86"))
    {
        return Err(DAMAGED);
    }
    Ok(exe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip(name: &str, content: &[u8]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(content).unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn rejects_untrusted_hosts_and_unsafe_or_wrong_architecture_packages() {
        assert!(asset_url(
            "https://release-assets.githubusercontent.com/test"
        ));
        assert!(!asset_url(
            "http://release-assets.githubusercontent.com/test"
        ));
        assert!(!asset_url(
            "https://release-assets.githubusercontent.com.example.com/test"
        ));
        let mut exe = vec![0; 128];
        exe[..2].copy_from_slice(b"MZ");
        exe[60] = 64;
        exe[64..70].copy_from_slice(b"PE\0\0\x64\x86");
        assert_eq!(extract(&zip("living-room.exe", &exe)).unwrap(), exe);
        assert_eq!(extract(&zip("../living-room.exe", &exe)), Err(DAMAGED));
        exe[68] = 0;
        assert_eq!(extract(&zip("living-room.exe", &exe)), Err(DAMAGED));
        assert_eq!(extract(b"broken"), Err(DAMAGED));
    }

    #[test]
    fn rejects_wrong_lengths_corruption_and_cancellation_before_unzipping() {
        let release = Release {
            version: semver::Version::new(1, 0, 0),
            size: 3,
            sha256: [0; 32],
        };
        assert_eq!(
            verify(&b"ab"[..], &release, |_| true),
            Err("Incomplete download")
        );
        assert_eq!(
            verify(&b"abcd"[..], &release, |_| true),
            Err("Wrong download size")
        );
        assert_eq!(
            verify(&b"abc"[..], &release, |_| true),
            Err("Checksum mismatch")
        );
        assert_eq!(verify(&b"abc"[..], &release, |_| false), Err("Cancelled"));
    }
}
