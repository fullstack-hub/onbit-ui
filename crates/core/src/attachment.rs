use std::{
    io,
    path::{Path, PathBuf},
};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
}
impl Attachment {
    pub fn from_file(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        let info = path.metadata()?;
        if !info.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "일반 파일을 선택하십시오.",
            ));
        }
        Ok(Self {
            path: path.into(),
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .replace(['\r', '\n'], " "),
            size: info.len(),
        })
    }
}
#[test]
fn real_attachment() {
    let f = Attachment::from_file("Cargo.toml").unwrap();
    assert!(f.size > 0);
    assert!(Attachment::from_file(".").is_err());
}
