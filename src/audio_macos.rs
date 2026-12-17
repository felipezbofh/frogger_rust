//! Low-latency streaming audio output via CoreAudio AudioQueue on macOS,
//! with a silent fallback on other platforms.

use std::sync::{Arc, Mutex};

const RING_CAPACITY: usize = 16_384;

pub struct AudioRingBuffer {
    buf: Vec<f32>,
    read_idx: usize,
    write_idx: usize,
    count: usize,
}

impl AudioRingBuffer {
    fn new() -> Self {
        Self {
            buf: vec![0.0; RING_CAPACITY],
            read_idx: 0,
            write_idx: 0,
            count: 0,
        }
    }

    pub fn push_slice(&mut self, samples: &[f32]) {
        for &s in samples {
            if self.count == RING_CAPACITY {
                self.read_idx = (self.read_idx + 1) % RING_CAPACITY;
                self.count -= 1;
            }
            self.buf[self.write_idx] = s;
            self.write_idx = (self.write_idx + 1) % RING_CAPACITY;
            self.count += 1;
        }
    }

    fn pop_into_stereo(&mut self, out_stereo: &mut [f32]) {
        let mut last = 0.0f32;
        for frame in out_stereo.chunks_exact_mut(2) {
            let s = if self.count > 0 {
                let v = self.buf[self.read_idx];
                self.read_idx = (self.read_idx + 1) % RING_CAPACITY;
                self.count -= 1;
                last = v;
                v
            } else {
                last *= 0.95;
                last
            };
            frame[0] = s;
            frame[1] = s;
        }
    }

    pub fn buffered_samples(&self) -> usize {
        self.count
    }
}

pub struct AudioOutput {
    ring: Arc<Mutex<AudioRingBuffer>>,
    #[cfg(target_os = "macos")]
    _backend: Option<macos::CoreAudioHandle>,
}

impl AudioOutput {
    pub fn new() -> Self {
        let ring = Arc::new(Mutex::new(AudioRingBuffer::new()));
        #[cfg(target_os = "macos")]
        let _backend = macos::start_audio_queue(Arc::clone(&ring));
        Self {
            ring,
            #[cfg(target_os = "macos")]
            _backend,
        }
    }

    pub fn push_samples(&self, samples: &[f32]) {
        if let Ok(mut guard) = self.ring.lock() {
            guard.push_slice(samples);
        }
    }

    pub fn buffered_samples(&self) -> usize {
        self.ring.lock().map(|g| g.buffered_samples()).unwrap_or(0)
    }
}

impl Default for AudioOutput {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::AudioRingBuffer;
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::{Arc, Mutex};

    const FORMAT_LINEAR_PCM: u32 = 0x6C70_636D;
    const FLAG_IS_FLOAT: u32 = 1 << 0;
    const FLAG_IS_PACKED: u32 = 1 << 3;
    const BUFFER_FRAMES: u32 = 1024;
    const NUM_BUFFERS: usize = 3;

    #[repr(C)]
    struct AudioStreamBasicDescription {
        m_sample_rate: f64,
        m_format_id: u32,
        m_format_flags: u32,
        m_bytes_per_packet: u32,
        m_frames_per_packet: u32,
        m_bytes_per_frame: u32,
        m_channels_per_frame: u32,
        m_bits_per_channel: u32,
        m_reserved: u32,
    }

    #[repr(C)]
    struct AudioQueueBuffer {
        m_audio_data_bytes_capacity: u32,
        m_audio_data: *mut c_void,
        m_audio_data_byte_size: u32,
        m_user_data: *mut c_void,
        m_packet_description_capacity: u32,
        m_packet_descriptions: *mut c_void,
        m_packet_description_count: u32,
    }

    type AudioQueueRef = *mut c_void;
    type AudioQueueBufferRef = *mut AudioQueueBuffer;
    type AudioQueueOutputCallback =
        Option<unsafe extern "C" fn(user_data: *mut c_void, aq: AudioQueueRef, buf: AudioQueueBufferRef)>;

    #[link(name = "AudioToolbox", kind = "framework")]
    extern "C" {
        fn AudioQueueNewOutput(
            in_format: *const AudioStreamBasicDescription,
            in_callback_proc: AudioQueueOutputCallback,
            in_user_data: *mut c_void,
            in_callback_run_loop: *mut c_void,
            in_callback_run_loop_mode: *mut c_void,
            in_flags: u32,
            out_aq: *mut AudioQueueRef,
        ) -> i32;
        fn AudioQueueAllocateBuffer(
            in_aq: AudioQueueRef,
            in_buffer_byte_size: u32,
            out_buffer: *mut AudioQueueBufferRef,
        ) -> i32;
        fn AudioQueueEnqueueBuffer(
            in_aq: AudioQueueRef,
            in_buffer: AudioQueueBufferRef,
            in_num_packet_descs: u32,
            in_packet_descs: *const c_void,
        ) -> i32;
        fn AudioQueueStart(in_aq: AudioQueueRef, in_start_time: *const c_void) -> i32;
        fn AudioQueueStop(in_aq: AudioQueueRef, in_immediate: bool) -> i32;
        fn AudioQueueDispose(in_aq: AudioQueueRef, in_immediate: bool) -> i32;
    }

    pub struct CoreAudioHandle {
        queue: AudioQueueRef,
        ring_ptr: *mut Arc<Mutex<AudioRingBuffer>>,
    }

    unsafe impl Send for CoreAudioHandle {}

    impl Drop for CoreAudioHandle {
        fn drop(&mut self) {
            unsafe {
                AudioQueueStop(self.queue, true);
                AudioQueueDispose(self.queue, true);
                drop(Box::from_raw(self.ring_ptr));
            }
        }
    }

    unsafe extern "C" fn aq_callback(
        user_data: *mut c_void,
        queue: AudioQueueRef,
        buffer: AudioQueueBufferRef,
    ) {
        let ring = &*(user_data as *const Arc<Mutex<AudioRingBuffer>>);
        let frames = (*buffer).m_audio_data_byte_size / 8;
        let out_slice =
            std::slice::from_raw_parts_mut((*buffer).m_audio_data as *mut f32, frames as usize * 2);
        if let Ok(mut guard) = ring.lock() {
            guard.pop_into_stereo(out_slice);
        } else {
            out_slice.fill(0.0);
        }
        AudioQueueEnqueueBuffer(queue, buffer, 0, ptr::null());
    }

    pub fn start_audio_queue(ring: Arc<Mutex<AudioRingBuffer>>) -> Option<CoreAudioHandle> {
        let fmt = AudioStreamBasicDescription {
            m_sample_rate: 44_100.0,
            m_format_id: FORMAT_LINEAR_PCM,
            m_format_flags: FLAG_IS_FLOAT | FLAG_IS_PACKED,
            m_bytes_per_packet: 8,
            m_frames_per_packet: 1,
            m_bytes_per_frame: 8,
            m_channels_per_frame: 2,
            m_bits_per_channel: 32,
            m_reserved: 0,
        };

        let ring_ptr = Box::into_raw(Box::new(ring));
        let mut queue: AudioQueueRef = ptr::null_mut();
        let status = unsafe {
            AudioQueueNewOutput(
                &fmt,
                Some(aq_callback),
                ring_ptr as *mut c_void,
                ptr::null_mut(),
                ptr::null_mut(),
                0,
                &mut queue,
            )
        };
        if status != 0 || queue.is_null() {
            unsafe { drop(Box::from_raw(ring_ptr)) };
            return None;
        }

        let buf_bytes = BUFFER_FRAMES * fmt.m_bytes_per_frame;
        for _ in 0..NUM_BUFFERS {
            let mut buf: AudioQueueBufferRef = ptr::null_mut();
            let alloc_res = unsafe { AudioQueueAllocateBuffer(queue, buf_bytes, &mut buf) };
            if alloc_res != 0 || buf.is_null() {
                unsafe {
                    AudioQueueDispose(queue, true);
                    drop(Box::from_raw(ring_ptr));
                }
                return None;
            }
            unsafe {
                (*buf).m_audio_data_byte_size = buf_bytes;
                ptr::write_bytes((*buf).m_audio_data as *mut u8, 0, buf_bytes as usize);
                AudioQueueEnqueueBuffer(queue, buf, 0, ptr::null());
            }
        }

        let start_res = unsafe { AudioQueueStart(queue, ptr::null()) };
        if start_res != 0 {
            unsafe {
                AudioQueueDispose(queue, true);
                drop(Box::from_raw(ring_ptr));
            }
            return None;
        }

        Some(CoreAudioHandle { queue, ring_ptr })
    }
}
