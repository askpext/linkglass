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
