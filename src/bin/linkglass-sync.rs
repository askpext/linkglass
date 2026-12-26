use std::io::{self, Read, Write};

fn relay() -> io::Result<()> {
    if std::env::args().nth(1).as_deref()
        != Some("chrome-extension://geddnpcgmnkaailhoihcpeakgkleeffd/")
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut size = [0; 4];
    let mut input = io::stdin().lock();
    input.read_exact(&mut size)?;
    let len = u32::from_le_bytes(size) as usize;
    if !(1..=65536).contains(&len) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = vec![0; len];
    input.read_exact(&mut data)?;
    for _ in 0..20 {
        if let Ok(mut pipe) = std::fs::OpenOptions::new()
            .write(true)
            .read(true)
            .open(r"\\.\pipe\Linkglass.Sync.v1")
        {
            pipe.write_all(&data)?;
            let mut ack = [0];
            pipe.read_exact(&mut ack)?;
            return if ack[0] == 1 {
                Ok(())
            } else {
                Err(io::ErrorKind::InvalidData.into())
            };
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    Err(io::ErrorKind::NotConnected.into())
}
fn main() -> io::Result<()> {
    let result = match relay() {
        Ok(()) => "true",
        Err(e) if e.kind() == io::ErrorKind::InvalidData => "false",
        _ => "null",
    };
    let mut out = io::stdout().lock();
    out.write_all(&(result.len() as u32).to_le_bytes())?;
    out.write_all(result.as_bytes())
}
