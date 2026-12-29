//! Model packs: locate on disk, or download from Hugging Face and unpack.
//!
//! tinyasr reads *uncompressed* `.tzf` files, but publishes them gzipped (`.tzf.gz`, ~30–38 MB). Kaapi
//! downloads the `.gz`, decompresses while streaming to `<dir>/<name>.part`, then renames, so a cancelled
//! or failed download never leaves a half-written model that looks complete.

use crate::{Error, Result};
use flate2::read::GzDecoder;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

pub const HF_BASE: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models";
pub const VAD_NAME: &str = "silero_vad.onnx";

#[derive(Debug, Clone)]
pub struct Progress {
    pub item: String,
    pub done: u64,
    pub total: Option<u64>,
}

pub struct ModelStore {
    /// Where downloaded / unpacked models live (app data dir).
    dir: PathBuf,
    /// Extra read-only folders to look in first (bundled resources, a tinyasr checkout, …).
    search: Vec<PathBuf>,
    base_url: String,
}

impl ModelStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        ModelStore { dir: dir.into(), search: Vec::new(), base_url: HF_BASE.to_string() }
    }

    pub fn with_search_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.search.push(dir.into());
        self
    }

    pub fn with_base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into();
        self
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn dirs(&self) -> impl Iterator<Item = &Path> {
        self.search.iter().map(|p| p.as_path()).chain(std::iter::once(self.dir.as_path()))
    }

    fn file_name(pack: &str) -> String {
        format!("{pack}.tzf")
    }

    /// Path of an installed (uncompressed) pack, if any.
    pub fn pack_path(&self, pack: &str) -> Option<PathBuf> {
        let n = Self::file_name(pack);
        self.dirs().map(|d| d.join(&n)).find(|p| p.is_file())
    }

    pub fn vad_path(&self) -> Option<PathBuf> {
        self.dirs().map(|d| d.join(VAD_NAME)).find(|p| p.is_file())
    }

    /// Whether `pack` came with the app (read-only) rather than being downloaded into the data folder.
    pub fn is_bundled_copy(&self, pack: &str) -> bool {
        let n = Self::file_name(pack);
        self.search.iter().any(|d| d.join(&n).is_file())
    }

    /// Delete a downloaded pack to free disk space. Packs that came with the app can't be removed.
    pub fn remove(&self, pack: &str) -> Result<()> {
        if self.is_bundled_copy(pack) {
            return Err(Error::msg("This language came with Kaapi and can't be removed"));
        }
        let p = self.dir.join(Self::file_name(pack));
        if !p.is_file() {
            return Err(Error::msg("That language isn't downloaded"));
        }
        fs::remove_file(p)?;
        Ok(())
    }

    /// Usable without a download: unpacked already, or shipped compressed with the app (unpacked on first use).
    /// English, Hindi and the South Indian pack come with every installer this way.
    pub fn is_available(&self, pack: &str) -> bool {
        let in_search = |name: String| self.search.iter().any(|d| d.join(&name).is_file());
        let pack_ok = self.pack_path(pack).is_some() || in_search(format!("{}.gz", Self::file_name(pack)));
        let vad_ok = self.vad_path().is_some() || in_search(format!("{VAD_NAME}.gz"));
        pack_ok && vad_ok
    }

    pub fn is_installed(&self, pack: &str) -> bool {
        self.pack_path(pack).is_some() && self.vad_path().is_some()
    }

    /// Make sure `pack` and the VAD model are available; returns `(pack_path, vad_path)`.
    pub fn ensure(&self, pack: &str, progress: &mut dyn FnMut(Progress)) -> Result<(PathBuf, PathBuf)> {
        fs::create_dir_all(&self.dir)?;
        let vad = match self.vad_path() {
            Some(p) => p,
            None => self.fetch(&format!("{VAD_NAME}.gz"), &self.dir.join(VAD_NAME), progress)?,
        };
        let packp = match self.pack_path(pack) {
            Some(p) => p,
            None => {
                let gz = format!("{}.gz", Self::file_name(pack));
                self.fetch(&gz, &self.dir.join(Self::file_name(pack)), progress)?
            }
        };
        Ok((packp, vad))
    }

    /// A `.gz` found in a search dir is unpacked locally; otherwise it is downloaded.
    fn fetch(&self, gz_name: &str, dest: &Path, progress: &mut dyn FnMut(Progress)) -> Result<PathBuf> {
        for d in &self.search {
            let local = d.join(gz_name);
            if local.is_file() {
                let total = fs::metadata(&local).ok().map(|m| m.len());
                let f = File::open(&local)?;
                unpack(f, total, gz_name, dest, progress)?;
                return Ok(dest.to_path_buf());
            }
        }
        #[cfg(feature = "download")]
        {
            let url = format!("{}/{}", self.base_url.trim_end_matches('/'), gz_name);
            let resp = ureq::get(&url).call().map_err(|e| Error::Net(format!("{url}: {e}")))?;
            let total = resp.header("Content-Length").and_then(|v| v.parse::<u64>().ok());
            unpack(resp.into_reader(), total, gz_name, dest, progress)?;
            Ok(dest.to_path_buf())
        }
        #[cfg(not(feature = "download"))]
        {
            Err(Error::Net(format!("{gz_name}: this build has no downloader")))
        }
    }
}

struct CountingReader<'a, R> {
    inner: R,
    done: u64,
    total: Option<u64>,
    item: String,
    cb: &'a mut dyn FnMut(Progress),
    last_report: u64,
}

impl<R: Read> Read for CountingReader<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.done += n as u64;
        // report roughly every 256 KiB, and at the end
        if n == 0 || self.done - self.last_report >= 256 * 1024 {
            self.last_report = self.done;
            (self.cb)(Progress { item: self.item.clone(), done: self.done, total: self.total });
        }
        Ok(n)
    }
}

/// Decompress a gzip stream into `dest` via `dest.part`, then rename.
fn unpack(reader: impl Read, total: Option<u64>, item: &str, dest: &Path, progress: &mut dyn FnMut(Progress)) -> Result<()> {
    let part = dest.with_extension(match dest.extension() {
        Some(e) => format!("{}.part", e.to_string_lossy()),
        None => "part".to_string(),
    });
    let counting = CountingReader { inner: reader, done: 0, total, item: item.to_string(), cb: progress, last_report: 0 };
    let mut gz = GzDecoder::new(counting);
    let result = (|| -> Result<()> {
        let mut out = BufWriter::new(File::create(&part)?);
        io::copy(&mut gz, &mut out)?;
        out.flush()?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    // the decoder may stop reading at the gzip trailer, so always report completion
    let c = gz.into_inner();
    (c.cb)(Progress { item: c.item.clone(), done: c.done.max(c.total.unwrap_or(0)), total: c.total });
    fs::rename(&part, dest)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};

    fn gz(bytes: &[u8]) -> Vec<u8> {
        let mut e = GzEncoder::new(Vec::new(), Compression::fast());
        e.write_all(bytes).unwrap();
        e.finish().unwrap()
    }

    #[test]
    fn unpacks_local_gz_from_search_dir_and_reports_progress() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        fs::write(src.path().join("silero_vad.onnx.gz"), gz(b"vad-bytes")).unwrap();
        fs::write(src.path().join("p.tzf.gz"), gz(&vec![7u8; 1_000_000])).unwrap();

        let store = ModelStore::new(dst.path()).with_search_dir(src.path());
        assert!(!store.is_installed("p"));
        let mut events = 0;
        let (pack, vad) = store.ensure("p", &mut |_p| events += 1).unwrap();
        assert_eq!(fs::read(&vad).unwrap(), b"vad-bytes");
        assert_eq!(fs::metadata(&pack).unwrap().len(), 1_000_000);
        assert!(events > 0);
        assert!(store.is_installed("p"));
        // no leftovers
        assert!(!dst.path().join("p.tzf.part").exists());
    }

    #[test]
    fn corrupt_download_leaves_no_partial_file() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        fs::write(src.path().join("silero_vad.onnx.gz"), gz(b"v")).unwrap();
        fs::write(src.path().join("bad.tzf.gz"), b"this is not gzip").unwrap();
        let store = ModelStore::new(dst.path()).with_search_dir(src.path());
        assert!(store.ensure("bad", &mut |_| {}).is_err());
        assert!(!dst.path().join("bad.tzf").exists());
        assert!(!dst.path().join("bad.tzf.part").exists());
    }

    #[test]
    fn bundled_gz_counts_as_available_and_unpacks_on_ensure() {
        let bundled = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        fs::write(bundled.path().join("silero_vad.onnx.gz"), gz(b"v")).unwrap();
        fs::write(bundled.path().join("hi.tzf.gz"), gz(b"hindi")).unwrap();
        let store = ModelStore::new(data.path()).with_search_dir(bundled.path()).with_base_url("http://127.0.0.1:9");
        assert!(store.is_available("hi"), "shipped compressed: no download needed");
        assert!(!store.is_installed("hi"));
        assert!(!store.is_available("bn"));
        store.ensure("hi", &mut |_| {}).unwrap(); // unpacks locally, never touches the network
        assert!(store.is_installed("hi"));
    }

    #[test]
    fn remove_only_downloaded_packs() {
        let bundled = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        fs::write(bundled.path().join("b.tzf"), b"m").unwrap();
        fs::write(data.path().join("d.tzf"), b"m").unwrap();
        let store = ModelStore::new(data.path()).with_search_dir(bundled.path());
        assert!(store.remove("b").is_err());
        assert!(store.remove("d").is_ok());
        assert!(!data.path().join("d.tzf").exists());
        assert!(store.remove("d").is_err());
    }

    #[test]
    fn already_installed_is_not_refetched() {
        let dst = tempfile::tempdir().unwrap();
        fs::write(dst.path().join("silero_vad.onnx"), b"v").unwrap();
        fs::write(dst.path().join("x.tzf"), b"m").unwrap();
        // unreachable base URL: any attempted download would fail
        let store = ModelStore::new(dst.path()).with_base_url("http://127.0.0.1:9");
        assert!(store.ensure("x", &mut |_| {}).is_ok());
    }
}
