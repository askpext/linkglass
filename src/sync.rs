use std::{ffi::c_void, sync::mpsc, time::Duration};
unsafe extern "C" {
    fn receive_sync(buf: *mut u8, capacity: u32, size: *mut u32) -> *mut c_void;
    fn reply_sync(pipe: *mut c_void, accepted: u8);
}
pub struct Message {
    pub data: Vec<u8>,
    pub reply: mpsc::Sender<bool>,
}
pub fn listen() -> mpsc::Receiver<Message> {
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        loop {
            let mut data = vec![0; 65536];
            let mut size = 0;
            // The blocking bridge owns the handle until reply_sync closes it.
            let pipe = unsafe { receive_sync(data.as_mut_ptr(), data.len() as u32, &mut size) };
            if pipe.is_null() {
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }
            data.truncate(size as usize);
            let (reply, ack) = mpsc::channel();
            let accepted = tx.try_send(Message { data, reply }).is_ok()
                && ack.recv_timeout(Duration::from_secs(8)).unwrap_or(false);
            unsafe { reply_sync(pipe, accepted as u8) };
        }
    });
    rx
}

#[cfg(test)]
#[test]
fn native_host_round_trip() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let Some(host) = std::env::var_os("LINKGLASS_TEST_HOST") else {
        return;
    };
    let rx = listen();
    let mut home = crate::home::Home::default();
    for data in [
        r#"{"source":"www.jio.com","kind":"usage","rows":["Used 11 GB"]}"#,
        r#"{"source":"192.0.2.1","kind":"devices","rows":["TV 192.0.2.3"]}"#,
        r#"{"source":"www.jio.com","kind":"usage","rows":["Used 12 GB"]}"#,
        r#"{"source":"192.0.2.1","kind":"devices","rows":["TV 192.0.2.3","Phone 192.0.2.4"]}"#,
    ] {
        let mut child = Command::new(&host)
            .arg("chrome-extension://geddnpcgmnkaailhoihcpeakgkleeffd/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        input.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
        input.write_all(data.as_bytes()).unwrap();
        drop(input);
        let message = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(message.data, data.as_bytes());
        message
            .reply
            .send(home.sync(&message.data, "192.0.2.1"))
            .unwrap();
        let result = child.wait_with_output().unwrap();
        assert_eq!(result.stdout, b"\x04\0\0\0true");
    }
}
