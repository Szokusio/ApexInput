//! One local command: ask a running SWCC to present its window.
//! Only the process holding swcc.lock may bind or clean up the socket.
use std::{
    fs, io,
    os::unix::{fs::FileTypeExt, net::UnixDatagram},
    path::{Path, PathBuf},
};

pub struct Listener {
    socket: UnixDatagram,
    path: PathBuf,
}
impl Listener {
    pub fn start(lock: &Path) -> io::Result<Self> {
        let path = lock.with_extension("sock");
        if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_socket()) {
            fs::remove_file(&path)?;
        }
        let socket = UnixDatagram::bind(&path)?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket, path })
    }
    pub fn requested(&self) -> bool {
        let mut buf = [0; 8];
        matches!(self.socket.recv(&mut buf), Ok(4)) && &buf[..4] == b"show"
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
pub fn show(lock: &Path) -> io::Result<()> {
    let socket = UnixDatagram::unbound()?;
    socket.set_nonblocking(true)?;
    socket.send_to(b"show", lock.with_extension("sock"))?;
    Ok(())
}
#[test]
fn show_once_and_clean_up() {
    let root = std::env::temp_dir().join(format!("swcc-instance-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let path = root.join("swcc.lock");
    let listener = Listener::start(&path).unwrap();
    assert!(!listener.requested());
    show(&path).unwrap();
    assert!(listener.requested());
    assert!(!listener.requested());
    drop(listener);
    assert!(!path.with_extension("sock").exists());
    fs::write(path.with_extension("sock"), "keep").unwrap();
    assert!(Listener::start(&path).is_err());
    assert_eq!(
        fs::read_to_string(path.with_extension("sock")).unwrap(),
        "keep"
    );
    fs::remove_dir_all(root).unwrap();
}
