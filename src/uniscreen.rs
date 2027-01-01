//! Device edge for the opt-in freestanding Ny/Matrix workspace owner.
//! Ny owns the desktop. The only outward operations here are the existing
//! copied physical input, idle, display update and orderly exit rites.
//! The optional queue profile also negotiates a private scene body.

use super::{frame_height, frame_width, rite_bridge, rite_physical_input_v1};
use anomalous_workspace_service::keyboard_state;
use core::arch::asm;
use core::ptr;
use core::sync::atomic::{AtomicPtr, Ordering};

#[path = "uniscreen_canvas.rs"]
mod canvas;
#[path = "uniscreen_desks.rs"]
mod desks;
#[path = "uniscreen_raster.rs"]
mod raster;
use raster::primitive;

const _: () =
    assert!(frame_width as usize == raster::width && frame_height as usize == raster::height);

unsafe extern "C" {
    fn nyrt_heap_init(base: *mut u8, size: u64);
    fn __ny_entry() -> i32;
    #[cfg(feature = "uniscreen_queue")]
    fn exec_anomalous_vesper_radeon_sdma_guest() -> i32;
    static anomalous_workspace_service_image_start: u8;
    static anomalous_workspace_service_image_payload_end: u8;
}

#[repr(align(16))]
struct arena([u8; 4096]);

struct transport {
    bridge: rite_bridge,
    keyboard: keyboard_state,
    pointer: pointer,
    pending: Option<rite_physical_input_v1>,
    display_words: [u64; 6],
    pending_canvas: Option<canvas::profile>,
    launch_desks: [i64; 4],
    pending_desks: Option<desks::profile>,
    launch_views: [i64; 24],
    pending_view: Option<desks::view_edit>,
    #[cfg(feature = "uniscreen_queue")]
    queue: raster::scene_queue,
    commands: &'static mut [primitive; raster::capacity],
    layers: raster::composition,
    count: usize,
    last_usage: [i64; 2],
}

// Only this task can reach its BSS. Keep the list out of Ny's call stack.
static mut display_list: [primitive; raster::capacity] = [primitive::empty; raster::capacity];
static active: AtomicPtr<transport> = AtomicPtr::new(ptr::null_mut());

fn withdraw() -> ! {
    // SAFETY: A broken transport must never continue, retry partial output
    // or let Ny assume a frame committed. The workspace contains user faults.
    unsafe { asm!("ud2", options(noreturn, nomem, nostack)) }
}

#[unsafe(no_mangle)]
extern "C" fn __ny_host_fail(_message: *const u8) -> ! {
    withdraw()
}

#[unsafe(no_mangle)]
extern "C" fn anomalous_workspace_service_run(
    word0: u64,
    word1: u64,
    word2: u64,
    word3: u64,
    word4: u64,
    word5: u64,
) -> ! {
    let mut region = arena([0; 4096]);
    let list = &raw mut display_list;
    // Copy both private launch records before the first rite reuses the
    // mailbox. The kernel leaves absent records zeroed independently.
    let mut seed = [0; 36];
    super::read_bytes(0, &mut seed);
    let mut views = [0; 196];
    super::read_bytes(seed.len(), &mut views);
    let mut session = transport {
        bridge: rite_bridge { sequence: 0 },
        keyboard: keyboard_state::new(),
        pointer: pointer::new(),
        pending: None,
        // The entry stub passes through six scalar registers unchanged.
        // Their interpretation belongs to the Ny presenter.
        display_words: [word0, word1, word2, word3, word4, word5],
        pending_canvas: None,
        launch_desks: desks::profile::seed(&seed),
        pending_desks: None,
        launch_views: desks::views_seed(&views),
        pending_view: None,
        #[cfg(feature = "uniscreen_queue")]
        queue: raster::scene_queue::new(word4),
        // SAFETY: The workspace enters exactly once in a fresh address space.
        // Only this session borrows the list until the task is withdrawn.
        commands: unsafe { &mut *list },
        layers: raster::composition::new(),
        count: 0,
        last_usage: [0; 2],
    };
    active.store(&raw mut session, Ordering::Release);
    // SAFETY: The pinned assembler emits i32 @__ny_entry(). The aligned
    // private region and transport both outlive this synchronous entry.
    // No Rust reference to either is used during it.
    let status = unsafe {
        nyrt_heap_init(region.0.as_mut_ptr(), region.0.len() as u64);
        // This second inspected Ny entry uses the same runtime. Finish
        // its context and close the packet sink before entering the desk.
        #[cfg(feature = "uniscreen_queue")]
        if matches!(word4 >> 32, 5 | 6) {
            let result = exec_anomalous_vesper_radeon_sdma_guest();
            with_transport(|session| {
                session.queue.sdma_seal(result);
                0
            });
        }
        __ny_entry()
    };
    active.store(ptr::null_mut(), Ordering::Release);
    if status == 0 {
        let _ = session.bridge.exit();
    }
    withdraw()
}

fn with_transport(call: impl FnOnce(&mut transport) -> i64) -> i64 {
    let owner = active.swap(ptr::null_mut(), Ordering::Acquire);
    // SAFETY: Only the entry above publishes a live transport. Removing the
    // pointer before borrowing also makes nested callbacks fail closed.
    let Some(session) = (unsafe { owner.as_mut() }) else {
        withdraw()
    };
    let result = call(session);
    active.store(owner, Ordering::Release);
    result
}

#[cfg(feature = "uniscreen_queue")]
#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vesper_radeon_sdma_guest_mode() -> i64 {
    with_transport(|session| session.queue.sdma_mode())
}

#[cfg(feature = "uniscreen_queue")]
#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vesper_radeon_sdma_guest_emit(index: i64, value: i64) -> i64 {
    with_transport(|session| session.queue.sdma_emit(index, value))
}

fn push(op: primitive) -> i64 {
    with_transport(|session| {
        if !session.layers.accepts(session.count, &op) {
            withdraw();
        }
        let Some(slot) = session.commands.get_mut(session.count) else {
            withdraw()
        };
        *slot = op;
        session.count += 1;
        0
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_advance(ascii: i64, size: i64) -> i64 {
    raster::advance(ascii, size)
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_ember_tide(phase: i64, light: i64) -> i64 {
    push(primitive::ember_tide(phase, light))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_ember_tide_palette(
    phase: i64,
    light: i64,
    palette: i64,
) -> i64 {
    push(primitive::ember_tide_palette(phase, light, palette))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_radial(
    x: i64,
    y: i64,
    rx: i64,
    ry: i64,
    colour: i64,
    alpha: i64,
) -> i64 {
    push(primitive::gradient(x, y, rx, ry, colour, alpha))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_vignette(
    colour: i64,
    opacity: i64,
    start: i64,
) -> i64 {
    push(primitive::edge_wash(colour, opacity, start))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_display_word(index: i64) -> i64 {
    with_transport(|session| {
        // PCI occupies six low halves. The first four high halves carry
        // the optional DDC timing. Word 10 stays private to the queue.
        // Word 11 is the Canvas profile at launch, zero when absent.
        match index {
            0..=5 => i64::from(session.display_words[index as usize] as u32),
            6..=9 | 11 => (session.display_words[index as usize - 6] >> 32) as i64,
            #[cfg(feature = "uniscreen_queue")]
            12 => session.queue.provider(),
            #[cfg(feature = "uniscreen_queue")]
            13 => session.queue.readback_mode(),
            14..=17 => session.launch_desks[index as usize - 14],
            18..=41 => session.launch_views[index as usize - 18],
            42 => session.last_usage[0],
            43 => session.last_usage[1],
            _ => 0,
        }
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_canvas_profile(profile: i64) -> i64 {
    let Some(profile) = canvas::profile::new(profile) else {
        return 0;
    };
    with_transport(|session| {
        session.pending_canvas = Some(profile);
        1
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_desks_profile(
    first: i64,
    first_right: i64,
    second: i64,
    second_right: i64,
) -> i64 {
    let Some(profile) = desks::profile::new([first, first_right, second, second_right]) else {
        return 0;
    };
    with_transport(|session| {
        session.pending_desks = Some(profile);
        1
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_views_profile(
    slot: i64,
    left: i64,
    right: i64,
    name0: i64,
    name1: i64,
) -> i64 {
    with_transport(|session| {
        if session.pending_view.is_some() {
            return 0;
        }
        session.pending_view = desks::view_edit::new(slot, [left, right, name0, name1]);
        i64::from(session.pending_view.is_some())
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_layer(
    x: i64,
    y: i64,
    w: i64,
    h: i64,
    opacity: i64,
) -> i64 {
    with_transport(|session| {
        if !session.layers.begin(session.count, x, y, w, h, opacity) {
            withdraw();
        }
        0
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_rect(
    x: i64,
    y: i64,
    w: i64,
    h: i64,
    colour: i64,
) -> i64 {
    push(primitive::rectangle(x, y, w, h, colour))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_round(
    x: i64,
    y: i64,
    w: i64,
    h: i64,
    radius: i64,
    colour: i64,
) -> i64 {
    push(primitive::rounded(x, y, w, h, radius, colour))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_line(
    x: i64,
    y: i64,
    x2: i64,
    y2: i64,
    colour: i64,
) -> i64 {
    push(primitive::stroke(x, y, x2, y2, colour))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_glyph(
    x: i64,
    y: i64,
    scale: i64,
    colour: i64,
    ascii: i64,
) -> i64 {
    push(primitive::character(x, y, scale, colour, ascii))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_blur() -> i64 {
    with_transport(|session| {
        if !session.layers.blur_before_next_group() {
            withdraw();
        }
        0
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_present() -> i64 {
    with_transport(|session| {
        // Send each staged edit once, even if a refused queue later
        // replays this same display list as CPU rows.
        if let Some(profile) = session.pending_canvas.take() {
            session.bridge.preface(&profile.patch());
        }
        if let Some(profile) = session.pending_desks.take() {
            session.bridge.preface(&profile.patch());
        }
        if let Some(edit) = session.pending_view.take() {
            session.bridge.preface(&edit.patch());
        }
        #[cfg(feature = "uniscreen_queue")]
        if session
            .queue
            .present(
                &session.layers,
                &session.commands[..session.count],
                |bytes| session.bridge.scene_chunk(bytes),
            )
            .unwrap_or_else(|_| withdraw())
        {
            return session.complete_frame();
        }

        // A denial retires the queue before replay of this same list.
        session
            .layers
            .rows(&session.commands[..session.count], |row, pixels| {
                if session.bridge.row(row as u32, pixels).is_err() {
                    withdraw();
                }
            });
        session.complete_frame()
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_byte(text: *const u8, index: i64) -> i64 {
    let start = (&raw const anomalous_workspace_service_image_start).addr();
    let end = (&raw const anomalous_workspace_service_image_payload_end).addr();
    if !(0..96).contains(&index) || text.addr() < start || text.addr() >= end {
        return 0;
    }
    let mut result = 0;
    for offset in 0..(end - text.addr()).min(97) {
        // SAFETY: Each byte is in the immutable, fully backed image, including
        // the terminator. No heap object or mailbox is accepted.
        let value = unsafe { text.wrapping_add(offset).read_volatile() };
        if value == 0 {
            return result;
        }
        if offset == index as usize {
            result = i64::from(value);
        }
    }
    0
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_input(wakes: i64) -> i64 {
    if !(0..=16).contains(&wakes) {
        withdraw();
    }
    with_transport(|session| session.input(wakes).unwrap_or_else(|_| withdraw()))
}

impl rite_bridge {
    fn preface(&mut self, bytes: &[u8]) {
        self.private_patch(bytes)
            .and_then(Self::empty_ok)
            .unwrap_or_else(|_| withdraw());
    }

    fn private_patch(&mut self, bytes: &[u8]) -> Result<super::rite_reply, ()> {
        use super::{payload_offset, rite_operation, rite_payload_kind, rite_rights, write_bytes};

        write_bytes(payload_offset, bytes);
        self.call(
            rite_operation::display_update,
            rite_payload_kind::display_patch,
            rite_rights::display_update,
            bytes.len() as u32,
        )
    }

    #[cfg(feature = "uniscreen_queue")]
    fn scene_chunk(&mut self, bytes: &[u8]) -> Result<bool, ()> {
        use super::{rite_payload_kind, rite_status};

        let reply = self.private_patch(bytes)?;
        // call already checked the reply header, sequence and trace.
        if reply.status == rite_status::denied
            && reply.payload_kind == rite_payload_kind::none
            && reply.payload_size == 0
        {
            return Ok(false);
        }
        Self::empty_ok(reply)?;
        Ok(true)
    }
}

impl transport {
    // The last checked reply acknowledges the full frame and readback.
    fn complete_frame(&mut self) -> i64 {
        // Neither an unfinished queue batch nor a partial CPU replay can
        // replace the pair visible to the next paint.
        self.last_usage = self.layers.usage_words(self.count);
        self.count = 0;
        self.layers = raster::composition::new();
        0
    }

    fn input(&mut self, wakes: i64) -> Result<i64, ()> {
        let mut remaining = wakes;
        loop {
            let input = match self.pending.take() {
                Some(next) => next,
                None => match self.bridge.input()? {
                    Some(event) => event,
                    None => {
                        // Recheck input even after the final yield. Zero
                        // keeps the blocking input-only path. Each wake
                        // is an interrupt opportunity, not a clock.
                        if wakes != 0 {
                            if remaining == 0 {
                                return Ok(-2);
                            }
                            remaining -= 1;
                        }
                        self.bridge.idle()?;
                        continue;
                    }
                },
            };
            if input.is_pointer() || input.is_pointer_loss() {
                let steady = self.pointer.steady(&input);
                self.pointer.consume(&input)?;
                if input.is_pointer_loss() {
                    return Ok(-1);
                }
                // Coalesce at most sixteen ready motions, clamping each delta.
                // Never consume a key, loss record or button edge as motion.
                if steady {
                    for _ in 1..16 {
                        let Some(next) = self.bridge.input()? else {
                            break;
                        };
                        if !self.pointer.steady(&next) {
                            self.pending = Some(next);
                            break;
                        }
                        self.pointer.consume(&next)?;
                    }
                }
                return Ok(self.pointer.encoded());
            }
            let key = self.keyboard.consume(&input).map_err(|_| ())?;
            if input.is_loss() {
                self.pointer.await_release = self.pointer.buttons != 0;
                return Ok(-1);
            }
            if let Some((code, extended)) = key {
                return Ok(i64::from(code)
                    + 128 * i64::from(extended)
                    + 256 * i64::from(self.keyboard.shift())
                    + 512 * i64::from(self.keyboard.control())
                    + 1024 * i64::from(self.keyboard.alt()));
            }
        }
    }
}

struct pointer {
    generation: Option<u32>,
    sequence: Option<u64>,
    x: i64,
    y: i64,
    buttons: u8,
    await_release: bool,
}

impl pointer {
    fn new() -> Self {
        Self {
            generation: None,
            sequence: None,
            x: 512,
            y: 384,
            buttons: 0,
            await_release: true,
        }
    }

    fn steady(&self, event: &rite_physical_input_v1) -> bool {
        event.is_pointer()
            && self.sequence.is_some()
            && self.generation == Some(event.source_generation())
            && self.buttons == event.buttons()
    }

    fn consume(&mut self, event: &rite_physical_input_v1) -> Result<(), ()> {
        if self
            .generation
            .is_some_and(|old| old != event.source_generation())
            || self
                .sequence
                .is_some_and(|old| old.checked_add(1) != Some(event.sequence()))
            || (self.generation.is_some() && self.sequence.is_none() && event.sequence() != 0)
        {
            return Err(());
        }
        if event.is_pointer_loss() {
            self.generation = Some(event.new_generation());
            self.sequence = None;
            self.buttons = 0;
            self.await_release = true;
            return Ok(());
        }
        self.generation = Some(event.source_generation());
        self.sequence = Some(event.sequence());
        self.x = (self.x + i64::from(event.delta_x())).clamp(0, i64::from(frame_width) - 1);
        self.y = (self.y + i64::from(event.delta_y())).clamp(0, i64::from(frame_height) - 1);
        self.buttons = event.buttons();
        if self.buttons == 0 {
            self.await_release = false;
        }
        Ok(())
    }

    fn encoded(&self) -> i64 {
        let left = self.buttons & 1 != 0 && !self.await_release;
        1_000_000 + self.x + self.y * i64::from(frame_width) + 1_000_000 * i64::from(left)
    }
}
