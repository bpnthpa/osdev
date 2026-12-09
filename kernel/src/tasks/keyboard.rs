use crate::{print, serial_print, serial_println};
use conquer_once::spin::OnceCell;
use core::iter::Scan;
use core::pin::Pin;
use core::task::{Context, Poll};
use crossbeam_queue::ArrayQueue;
use futures_util::StreamExt;
use futures_util::stream::Stream;
use futures_util::task::AtomicWaker;
use pc_keyboard::{DecodedKey, HandleControl, PS2Keyboard, ScancodeSet1, layouts::Us104Key};
use spin::Mutex;

static SCANCODE_QUEUE: OnceCell<ArrayQueue<u8>> = OnceCell::uninit();
static WAKER: AtomicWaker = AtomicWaker::new();
static KEYBOARD: Mutex<PS2Keyboard<Us104Key, ScancodeSet1>> = Mutex::new(PS2Keyboard::new(
    ScancodeSet1::new(),
    Us104Key,
    HandleControl::MapLettersToUnicode,
));

pub struct ScancodeStream {
    _private: (),
}

impl ScancodeStream {
    pub fn new() -> Self {
        SCANCODE_QUEUE
            .try_init_once(|| ArrayQueue::new(100))
            .expect("Scancode queue already initialized");
        ScancodeStream { _private: () }
    }
}

impl Stream for ScancodeStream {
    type Item = u8;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        // serial_println!("Poll_next: Polling for next scancode ...");
        let queue = SCANCODE_QUEUE.try_get().expect("not initialized");

        if let Some(scancode) = queue.pop() {
            return Poll::Ready(Some(scancode));
        }
        WAKER.register(cx.waker());
        match queue.pop() {
            Some(scancode) => {
                WAKER.take();
                Poll::Ready(Some(scancode))
            }
            None => Poll::Pending,
        }
    }
}

pub fn add_scancode(scancode: u8) {
    let queue = SCANCODE_QUEUE.get().expect("Scancode queue uninitialized");
    if let Err(_) = queue.push(scancode) {
        serial_println!(
            " WARNING: scancode queue full; dropping keyboard input {:#04X}",
            scancode
        );
    } else {
        WAKER.wake();
    }
}

pub async fn handle_keypresses() {
    let mut scancodes = ScancodeStream { _private: () };

    let mut keyboard = KEYBOARD.lock();
    while let Some(scancode) = scancodes.next().await {
        if let Ok(Some(key_event)) = keyboard.add_byte(scancode) {
            if let Some(key) = keyboard.process_keyevent(key_event) {
                match key {
                    DecodedKey::Unicode(character) => print!("{}", character),
                    DecodedKey::RawKey(key) => serial_print!("RawKeyCode:[{:?}] ", key),
                }
            }
        }
    }
}

pub fn init() {
    serial_println!("Initializing keyboard module ...");
    ScancodeStream::new(); // Initialize the scancode stream
    serial_println!("... Keyboard module initialized.");
}
