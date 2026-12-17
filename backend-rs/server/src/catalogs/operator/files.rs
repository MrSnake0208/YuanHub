use super::{Result, discard, err, invalid, safe_id, storage};
use sha2::{Digest, Sha256};
use std::{io::Cursor, path::PathBuf, process::Stdio, time::Duration};
use tokio::{fs, io::AsyncWriteExt, sync::Mutex};
use yuanhub_application::operator::Image::{self, *};
pub(super) const IMAGES: [Image; 3] = [Avatar, Xinzhi, Portrait];
pub(super) fn field(i: Image) -> &'static str {
    match i {
        Avatar => "avatar",
        Xinzhi => "xinzhi",
        Portrait => "portrait",
    }
}
fn filename(i: Image, id: &str) -> String {
    format!("{id}.{}", if i == Avatar { "webp" } else { "png" })
}
pub(super) fn url(i: Image, id: &str) -> String {
    format!(
        "/{}/{}",
        if i == Portrait { "portraits" } else { field(i) },
        filename(i, id)
    )
}
pub(super) fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
pub(super) struct Files {
    roots: [PathBuf; 3],
    scripts: PathBuf,
    slot: Mutex<()>,
}
impl Files {
    pub(super) fn new(p: &crate::config::Properties) -> std::result::Result<Self, &'static str> {
        use crate::media::resolve;
        Ok(Self {
            roots: [
                resolve(p.get("share.avatar.dir"))?,
                resolve(p.get("share.xinzhi.dir"))?,
                resolve(p.get("share.portrait.dir"))?,
            ],
            scripts: resolve(p.get("share.portrait.normalizer-dir"))?,
            slot: Mutex::new(()),
        })
    }
    pub(super) async fn backfill(&self, i: Image, id: &str) -> Result<Option<String>> {
        if !safe_id(id) {
            return Ok(None);
        }
        let path = self.roots[i as usize].join(filename(i, id));
        match fs::symlink_metadata(&path).await {
            Ok(m) if !m.is_file() => return Ok(None),
            Err(e) if i == Avatar || e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(storage()),
            _ => {}
        }
        match fs::read(path).await {
            Ok(v) => Ok(Some(digest(&v))),
            Err(_) if i == Avatar => Ok(None),
            Err(_) => Err(storage()),
        }
    }
    pub(super) async fn change(&self, i: Image, id: &str, bytes: Option<&[u8]>) -> Result<()> {
        if !safe_id(id) {
            return Err(invalid(format!("Invalid operator id: {id}")));
        }
        let dir = &self.roots[i as usize];
        let target = dir.join(filename(i, id));
        let Some(bytes) = bytes else {
            return match fs::remove_file(target).await {
                Err(e) if i != Avatar && e.kind() != std::io::ErrorKind::NotFound => Err(storage()),
                _ => Ok(()),
            };
        };
        validate(i, bytes)?;
        fs::create_dir_all(dir).await.map_err(discard)?;
        let (file, temp) = tempfile::NamedTempFile::new_in(dir)
            .map_err(discard)?
            .into_parts();
        let mut file = fs::File::from_std(file);
        file.write_all(bytes).await.map_err(discard)?;
        file.flush().await.map_err(discard)?;
        temp.persist(target).map_err(discard)?;
        Ok(())
    }
    pub(super) async fn preview(&self, bytes: Vec<u8>) -> Result<Vec<u8>> {
        let unavailable = |msg| err(503, "portrait_processing_unavailable", msg);
        let failed = || unavailable("暂时无法处理立绘，请重新选图重试。");
        let _guard = self
            .slot
            .try_lock()
            .map_err(|_| unavailable("正在处理另一张立绘，请稍后重试。"))?;
        validate(Portrait, &bytes)?;
        let dir = tempfile::tempdir().map_err(|_| failed())?;
        let source = dir.path().join("source.png");
        let result = dir.path().join("result.png");
        fs::write(&source, bytes).await.map_err(|_| failed())?;
        let mut cmd = tokio::process::Command::new(self.scripts.join(".venv/bin/python"));
        cmd.args(["-I", "-B"])
            .arg(self.scripts.join("normalize.py"))
            .arg("--single-png")
            .arg(source)
            .arg(&result)
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let status = tokio::time::timeout(Duration::from_secs(20), cmd.status())
            .await
            .map_err(|_| unavailable("立绘处理超时，请重新选图重试。"))?
            .map_err(|_| failed())?;
        if status.code() == Some(10) {
            return Err(err(
                422,
                "portrait_face_unrecognized",
                "未能识别出单张清晰的人脸。",
            ));
        }
        if !status.success()
            || !(1..=2097152).contains(&fs::metadata(&result).await.map_err(|_| failed())?.len())
        {
            return Err(failed());
        }
        fs::read(result).await.map_err(|_| failed())
    }
}
fn validate(i: Image, bytes: &[u8]) -> Result<()> {
    if i == Avatar {
        if bytes.is_empty() {
            return Err(invalid("Avatar file is empty"));
        }
        if bytes.len() > 500 * 1024 {
            return Err(invalid("Avatar must not exceed 500KB"));
        }
        if !bytes.starts_with(b"RIFF") || bytes.get(8..12) != Some(b"WEBP") {
            return Err(invalid("Avatar must be a WebP image"));
        }
        return Ok(());
    }
    let (name, max, limit) = if i == Portrait {
        ("Portrait", 2097152, "2MB")
    } else {
        ("Xinzhi", 204800, "200KB")
    };
    if bytes.len() > max {
        return Err(invalid(format!("{name} must not exceed {limit}")));
    }
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(invalid(format!("{name} must be a PNG image")));
    }
    let bad = || invalid(format!("{name} must be a valid PNG image"));
    let mut dec = png::Decoder::new(Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND);
    let mut reader = dec.read_info().map_err(|_| bad())?;
    let (w, h) = reader.info().size();
    if i == Xinzhi && (w, h) != (140, 140) {
        return Err(invalid("Xinzhi must be 140×140 pixels"));
    }
    if i == Portrait && (!(300..=2048).contains(&w) || !(300..=2048).contains(&h)) {
        return Err(invalid(
            "Portrait width and height must each be between 300 and 2048 pixels",
        ));
    }
    let mut buf = vec![0; reader.output_buffer_size().ok_or_else(bad)?];
    let info = reader.next_frame(&mut buf).map_err(|_| bad())?;
    if !matches!(
        info.color_type,
        png::ColorType::Rgba | png::ColorType::GrayscaleAlpha
    ) {
        return Err(invalid(format!("{name} must have an alpha channel")));
    }
    Ok(())
}
