// Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
// SPDX-License-Identifier: MIT

//! The queue carries layers, canonical primitives and an optional SDMA
//! request. SDM2 includes GPU virtual ranges. The workspace has no device
//! mapping, host pointer or authority to submit commands directly.

use super::{capacity, composition, layer, primitive};

const record_size: usize = 12;

impl layer {
    fn record(self) -> [u8; record_size] {
        let mut bytes = [0; record_size];
        for (slot, field) in bytes.chunks_exact_mut(2).zip([
            self.first,
            self.left,
            self.top,
            // Negative spans have empty coverage in the row renderer.
            self.right.max(self.left),
            self.bottom.max(self.top),
        ]) {
            slot.copy_from_slice(&field.to_le_bytes());
        }
        bytes[10] = self.opacity;
        bytes
    }
}

impl primitive {
    fn record(self) -> [u8; record_size] {
        let mut bytes = [0; record_size];
        for (slot, field) in bytes
            .chunks_exact_mut(2)
            .zip([self.x, self.y, self.end, self.bottom])
        {
            slot.copy_from_slice(&field.to_le_bytes());
        }
        bytes[8..11].copy_from_slice(&self.colour);
        bytes[11] = self.tag;
        bytes
    }
}

#[cfg(any(feature = "uniscreen_queue", test))]
pub(crate) struct scene_queue {
    mode: u32,
    // Zero until Ny has produced both packets. Only the current frame
    // can use this generation, regardless of how many chunks it needs.
    next: u32,
    received: usize,
    packets: [u32; 40],
}

#[cfg(any(feature = "uniscreen_queue", test))]
impl scene_queue {
    // A local transition, never an incoming provider or packet profile.
    const retired: u32 = 7;

    pub(crate) fn new(word4: u64) -> Self {
        Self {
            mode: match word4 >> 32 {
                mode @ 3..=6 => mode as u32,
                _ => 0,
            },
            next: 0,
            received: 0,
            packets: [0; 40],
        }
    }

    fn words_per_slot(&self) -> usize {
        match self.mode {
            5 => 8,
            6 => 20,
            _ => 0,
        }
    }

    pub(crate) fn sdma_mode(&self) -> i64 {
        if self.next == 0 && self.words_per_slot() != 0 {
            i64::from(self.mode)
        } else {
            0
        }
    }

    pub(crate) fn sdma_emit(&mut self, index: i64, value: i64) -> i64 {
        if self.sdma_mode() == 0 {
            return 0;
        }
        // Poison an incomplete stream permanently, even if the producer
        // ignores refusal and tries to repeat a word or report success.
        if self.received >= 2 * self.words_per_slot()
            || index != self.received as i64
            || u32::try_from(value).is_err()
        {
            self.mode = 0;
            return 0;
        }
        self.packets[self.received] = value as u32;
        self.received += 1;
        1
    }

    pub(crate) fn sdma_seal(&mut self, result: i32) {
        if self.sdma_mode() != 0 {
            if result == 0 && self.received == 2 * self.words_per_slot() {
                self.next = 1;
            } else {
                self.mode = 0;
            }
        }
    }

    pub(crate) fn provider(&self) -> i64 {
        match self.mode {
            3 | 4 => i64::from(self.mode),
            5 | 6 if self.next != 0 => 3,
            _ => 0,
        }
    }

    // Word 13 describes the next presentation. Keep word 12 and submission
    // gated by provider(), including the successful seal of both SDMA slots.
    pub(crate) fn readback_mode(&self) -> i64 {
        if self.mode == Self::retired || self.provider() != 0 {
            i64::from(self.mode)
        } else {
            0
        }
    }

    // Return true only after every chunk has been acknowledged. Keep the
    // borrowed list untouched for immediate CPU replay on an explicit denial.
    #[inline(never)]
    pub(crate) fn present(
        &mut self,
        scene: &composition,
        ops: &[primitive],
        mut submit: impl FnMut(&[u8]) -> Result<bool, ()>,
    ) -> Result<bool, ()> {
        if self.provider() == 0 || ops.is_empty() {
            return Ok(false);
        }
        let layers = &scene.groups[1..scene.count];
        if ops.len() > capacity
            || ops.iter().enumerate().any(|(i, op)| !scene.accepts(i, op))
            || layers
                .last()
                .is_some_and(|g| usize::from(g.first) > ops.len())
        {
            return Err(());
        }
        // Leave the last four header bytes zero. Both SDMA extensions
        // (36 and 84 bytes) preserve the display rite's RGB triple rule.
        let mut bytes = [0; 4048];
        let words = self.words_per_slot();
        let header = if words != 0 {
            let slot = (self.next - 1) & 1;
            bytes[28..32].copy_from_slice(&self.next.to_le_bytes());
            bytes[32..36].copy_from_slice(&slot.to_le_bytes());
            bytes[36..40].copy_from_slice(if self.mode == 5 { b"SDM1" } else { b"SDM2" });
            let start = slot as usize * words;
            for (dst, word) in bytes[40..40 + words * 4]
                .chunks_exact_mut(4)
                .zip(&self.packets[start..start + words])
            {
                dst.copy_from_slice(&word.to_le_bytes());
            }
            44 + words * 4
        } else {
            40
        };
        let per_chunk = (bytes.len() - header) / record_size;
        bytes[..2].copy_from_slice(&(header as u16).to_le_bytes());
        bytes[2..4].copy_from_slice(&2_u16.to_le_bytes());
        bytes[4..8].copy_from_slice(b"VRQ1");
        bytes[8..12].copy_from_slice(&(ops.len() as u32).to_le_bytes());
        bytes[12..16].copy_from_slice(&(layers.len() as u32).to_le_bytes());
        let blur = if scene.blur < scene.count {
            scene.blur
        } else {
            0
        };
        bytes[16..20].copy_from_slice(&(blur as u32).to_le_bytes());
        let total = layers.len() + ops.len();
        let mut offset = 0;
        while offset < total {
            let count = (total - offset).min(per_chunk);
            bytes[20..24].copy_from_slice(&(offset as u32).to_le_bytes());
            bytes[24..28].copy_from_slice(&(count as u32).to_le_bytes());
            let size = header + count * record_size;
            for (index, dst) in (offset..).zip(bytes[header..size].chunks_exact_mut(record_size)) {
                let record = if index < layers.len() {
                    layers[index].record()
                } else {
                    ops[index - layers.len()].record()
                };
                dst.copy_from_slice(&record);
            }
            if !submit(&bytes[..size])? {
                self.mode = Self::retired;
                return Ok(false);
            }
            offset += count;
        }
        if words != 0 {
            if let Some(next) = self.next.checked_add(1) {
                self.next = next;
            } else {
                // The last frame was accepted. Future frames use CPU rows.
                self.mode = Self::retired;
            }
        }
        Ok(true)
    }
}

#[cfg(target_os = "linux")]
mod host {
    use super::super::{
        ember_tide, height, layer_capacity, line, radial, rect, round, vignette, width,
    };
    use super::{capacity, composition, primitive, record_size};

    fn word(bytes: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
    }

    impl composition {
        /// Reconstruct one host-owned scene after transport framing. Rebuild
        /// every field with the scalar renderer's constructors and reject
        /// noncanonical encodings, including truncation and trailing records.
        pub fn decode_scene(
            ops: usize,
            layers: usize,
            blur: usize,
            records: &[u8],
        ) -> Option<(Self, Vec<primitive>)> {
            if ops == 0
                || ops > capacity
                || layers > layer_capacity
                || blur > layers
                || records.len() != (ops + layers) * record_size
            {
                return None;
            }
            let mut scene = Self::new();
            let (groups, commands) = records.split_at(layers * record_size);
            for (i, bytes) in groups.chunks_exact(record_size).enumerate() {
                let first = usize::from(word(bytes, 0));
                let [l, t, r, b] = [2, 4, 6, 8].map(|at| i64::from(word(bytes, at)));
                if first > ops
                    || l > r
                    || t > b
                    || (blur == i + 1 && !scene.blur_before_next_group())
                    || !scene.begin(first, l, t, r - l, b - t, i64::from(bytes[10]))
                    || scene.groups[i + 1].record() != bytes
                {
                    return None;
                }
            }
            let mut list = Vec::with_capacity(ops);
            for bytes in commands.chunks_exact(record_size) {
                let op = primitive::decode_record(bytes)?;
                if op.record() != bytes || !scene.accepts(list.len(), &op) {
                    return None;
                }
                list.push(op);
            }
            Some((scene, list))
        }
    }

    // Cropping preserves one radius outside the viewport. For a sliver
    // narrower than a diameter, restore just enough of the hidden side for
    // the constructor to reproduce the original circle centre and clip.
    fn recover_axis(start: i64, end: i64, limit: usize, radius: i64) -> (i64, i64) {
        let length = end - start;
        if length < 2 * radius {
            if start == -radius {
                return (end - 2 * radius, 2 * radius);
            }
            if end == limit as i64 + radius {
                return (start, 2 * radius);
            }
        }
        (start, length)
    }

    impl primitive {
        fn decode_record(bytes: &[u8]) -> Option<Self> {
            let [x, y, end, bottom] = [0, 2, 4, 6].map(|at| i64::from(word(bytes, at) as i16));
            let rgb = i64::from(u32::from_be_bytes([0, bytes[8], bytes[9], bytes[10]]));
            Some(match bytes[11] {
                rect => Self::rectangle(x, y, end - x, bottom - y, rgb),
                line => Self::stroke(x, y, end, bottom, rgb),
                radial => Self::gradient(
                    x,
                    y,
                    (end & 4095) + 1,
                    (bottom & 4095) + 1,
                    rgb,
                    ((end >> 12) & 15) | ((bottom >> 8) & 240),
                ),
                vignette => Self::edge_wash(rgb, end, bottom),
                ember_tide => Self::ember_tide_palette(x, y, end),
                byte @ 32..=126 => Self::character(x, y, end, rgb, i64::from(byte)),
                tag @ 129..=255 => {
                    let radius = i64::from(tag - round);
                    let (x, w) = recover_axis(x, end, width, radius);
                    let (y, h) = recover_axis(y, bottom, height, radius);
                    Self::rounded(x, y, w, h, radius, rgb)
                }
                _ => return None,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::scene_queue;
    use super::{capacity, composition, primitive, record_size};

    fn chunks(scene: &composition, ops: &[primitive]) -> Vec<Vec<u8>> {
        let mut packets = Vec::new();
        let mut queue = scene_queue::new(3 << 32);
        assert_eq!(
            queue.present(scene, ops, |body| {
                packets.push(body.to_vec());
                Ok(true)
            }),
            Ok(true)
        );
        packets
    }

    fn sdma_words(slot: u32) -> [u32; 8] {
        [
            1,
            0x2fffff,
            0,
            0x10000000,
            0,
            0x20000000 + slot * 0x400000,
            0,
            0,
        ]
    }

    fn sdma_virtual_words(slot: u32) -> [u32; 20] {
        let destination = [0x302000, 0x603000][slot as usize];
        let commands = [0x904000, 0x906000][slot as usize];
        [
            1,
            0x2fffff,
            0,
            0x1000,
            2,
            destination,
            2,
            0,
            0x1000,
            2,
            0x300000,
            1,
            destination,
            2,
            0x300000,
            2,
            commands,
            2,
            4096,
            1,
        ]
    }

    fn pending(mode: u64) -> scene_queue {
        let mut queue = scene_queue::new((mode << 32) | 0x8d01103c);
        assert_eq!(queue.sdma_mode(), mode as i64);
        for slot in [0, 1] {
            let words = match mode {
                5 => sdma_words(slot).to_vec(),
                6 => sdma_virtual_words(slot).to_vec(),
                _ => panic!(),
            };
            let start = slot as usize * words.len();
            for (i, word) in words.into_iter().enumerate() {
                assert_eq!(queue.sdma_emit((start + i) as i64, i64::from(word)), 1);
            }
        }
        assert_eq!(queue.provider(), 0);
        assert_eq!(queue.readback_mode(), 0);
        queue
    }

    #[test]
    fn sdma_accepts_only_a_complete_ordered_entry() {
        for mode in [0, 3, 4, 7] {
            let mut queue = scene_queue::new(mode << 32);
            assert_eq!(queue.sdma_mode(), 0);
            assert_eq!(queue.sdma_emit(0, 1), 0);
            queue.sdma_seal(0);
            assert_eq!(
                queue.provider(),
                if mode == 3 || mode == 4 {
                    mode as i64
                } else {
                    0
                }
            );
        }
        for (mode, length) in [(5, 16), (6, 40)] {
            check_sdma_stream(mode, length);
        }
    }

    fn check_sdma_stream(mode: u64, length: i64) {
        for (index, word) in [(-1, 0), (1, 0), (0, -1), (0, 1 << 32)] {
            let mut queue = scene_queue::new(mode << 32);
            assert_eq!(queue.sdma_mode(), mode as i64);
            assert_eq!(queue.sdma_emit(index, word), 0);
            assert_eq!(queue.sdma_emit(0, 1), 0);
            queue.sdma_seal(0);
            assert_eq!(queue.provider(), 0);
            assert_eq!(queue.readback_mode(), 0);
        }
        for partial in 0..length {
            let mut queue = scene_queue::new(mode << 32);
            assert_eq!(queue.sdma_mode(), mode as i64);
            for i in 0..partial {
                assert_eq!(queue.sdma_emit(i, 1), 1);
            }
            queue.sdma_seal(0);
            assert_eq!(queue.provider(), 0);
            assert_eq!(queue.readback_mode(), 0);
            assert_eq!(queue.sdma_mode(), 0);
            assert_eq!(queue.sdma_emit(partial, 1), 0);
        }
        let mut queue = pending(mode);
        queue.sdma_seal(1);
        queue.sdma_seal(0);
        assert_eq!(queue.provider(), 0);
        assert_eq!(queue.readback_mode(), 0);
        let mut queue = pending(mode);
        assert_eq!(queue.sdma_emit(length, 0), 0);
        queue.sdma_seal(0);
        assert_eq!(queue.provider(), 0);
        assert_eq!(queue.readback_mode(), 0);
    }

    #[test]
    fn sdma_repeats_the_packet_and_rotates_only_on_complete_frames() {
        check_sdma_chunks(5, 76, 331, b"SDM1", sdma_words);
    }

    #[test]
    fn sdma_virtual_chunks_bind_the_selected_packet_and_all_three_descriptors() {
        check_sdma_chunks(6, 124, 327, b"SDM2", sdma_virtual_words);
    }

    fn check_sdma_chunks<const N: usize>(
        mode: u64,
        header: usize,
        limit: usize,
        tag: &[u8; 4],
        expected: fn(u32) -> [u32; N],
    ) {
        let mut queue = pending(mode);
        queue.sdma_seal(0);
        assert_eq!(queue.sdma_mode(), 0);
        assert_eq!(queue.provider(), 3);
        assert_eq!(queue.sdma_emit(0, 2), 0);
        let mut scene = composition::new();
        let ops = [primitive::rectangle(0, 0, 4, 4, 0xaabbcc); capacity];
        assert_eq!(queue.present(&scene, &[], |_| panic!()), Ok(false));
        for (sequence, n) in (1_u32..).zip([limit, limit + 1, capacity, 1, capacity]) {
            if sequence == 5 {
                for i in 0..24 {
                    assert!(scene.begin(i, 0, 0, 10, 10, 255));
                }
            }
            let total = n + scene.count - 1;
            let slot = (sequence - 1) & 1;
            let mut offset = 0;
            assert_eq!(
                queue.present(&scene, &ops[..n], |bytes| {
                    let count = (total - offset).min(limit);
                    assert_eq!(bytes.len(), header + count * record_size);
                    assert_eq!((bytes.len() - 40) % 3, 0);
                    assert!(bytes.len() <= 4056);
                    assert_eq!(&bytes[..2], &(header as u16).to_le_bytes());
                    assert_eq!(&bytes[2..8], b"\x02\0VRQ1");
                    assert_eq!(&bytes[20..24], &(offset as u32).to_le_bytes());
                    assert_eq!(&bytes[24..28], &(count as u32).to_le_bytes());
                    assert_eq!(&bytes[28..32], &sequence.to_le_bytes());
                    assert_eq!(&bytes[32..36], &slot.to_le_bytes());
                    assert_eq!(&bytes[36..40], tag);
                    assert_eq!(40 + N * 4, header - 4);
                    for (word, value) in bytes[40..header - 4].chunks_exact(4).zip(expected(slot)) {
                        assert_eq!(word, value.to_le_bytes());
                    }
                    assert_eq!(&bytes[header - 4..header], &[0; 4]);
                    let first = if offset < scene.count - 1 {
                        scene.groups[offset + 1].record()
                    } else {
                        ops[offset - (scene.count - 1)].record()
                    };
                    assert_eq!(&bytes[header..header + record_size], &first);
                    offset += count;
                    Ok(true)
                }),
                Ok(true)
            );
            assert_eq!(offset, total);
        }
    }

    #[test]
    fn sdma_refusal_and_generation_exhaustion_are_terminal() {
        for mode in [5, 6] {
            check_sdma_retirement(mode);
        }
    }

    fn check_sdma_retirement(mode: u64) {
        let scene = composition::new();
        let ops = [primitive::rectangle(0, 0, 1, 1, 0xaabbcc); 332];
        let mut queue = pending(mode);
        queue.sdma_seal(0);
        let mut calls = 0;
        assert_eq!(
            queue.present(&scene, &ops, |_| {
                calls += 1;
                Ok(calls == 1)
            }),
            Ok(false)
        );
        assert_eq!(calls, 2);
        assert_eq!(queue.next, 1);
        assert_eq!(queue.provider(), 0);
        assert_eq!(queue.readback_mode(), 7);
        assert_eq!(queue.present(&scene, &ops, |_| panic!()), Ok(false));
        let mut queue = pending(mode);
        queue.sdma_seal(0);
        queue.next = u32::MAX;
        assert_eq!(
            queue.present(&scene, &ops, |bytes| {
                assert_eq!(&bytes[28..32], &u32::MAX.to_le_bytes());
                Ok(true)
            }),
            Ok(true)
        );
        assert_eq!(queue.provider(), 0);
        assert_eq!(queue.readback_mode(), 7);
        assert_eq!(queue.present(&scene, &ops, |_| panic!()), Ok(false));
    }

    #[test]
    fn readback_mode_tracks_the_live_queue_and_never_revives_a_retired_session() {
        let scene = composition::new();
        let ops = [primitive::rectangle(0, 0, 4, 4, 0xaabbcc)];
        for (mode, provider) in [(3, 3), (4, 4), (5, 3), (6, 3)] {
            let mut queue = match mode {
                5 | 6 => pending(mode),
                _ => scene_queue::new(mode << 32),
            };
            queue.sdma_seal(0);
            assert_eq!(queue.provider(), provider);
            assert_eq!(queue.readback_mode(), mode as i64);
            assert_eq!(queue.present(&scene, &ops, |_| Ok(true)), Ok(true));
            assert_eq!(queue.readback_mode(), mode as i64);
            assert_eq!(queue.present(&scene, &ops, |_| Ok(false)), Ok(false));
            assert_eq!(queue.provider(), 0);
            assert_eq!(queue.readback_mode(), 7);
            assert_eq!(queue.sdma_emit(0, 1), 0);
            queue.sdma_seal(0);
            assert_eq!(queue.present(&scene, &ops, |_| panic!()), Ok(false));
            assert_eq!(queue.readback_mode(), 7);
            assert_eq!(scene_queue::new(0).readback_mode(), 0);
        }
    }

    #[test]
    fn scene_header_and_records_have_one_wire_order() {
        let mut scene = composition::new();
        assert!(scene.blur_before_next_group());
        assert!(scene.begin(0, 18, 52, 256, 512, 71));
        let packets = chunks(&scene, &[primitive::stroke(-3, 6, 8, 300, 0xabcdef)]);
        assert_eq!(packets.len(), 1);
        assert_eq!(
            packets[0],
            [
                40, 0, 2, 0, b'V', b'R', b'Q', b'1', 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0,
                0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 18, 0, 52, 0, 18, 1, 52,
                2, 71, 0, 253, 255, 6, 0, 8, 0, 44, 1, 171, 205, 239, 1,
            ]
        );
    }

    #[test]
    fn queue_negotiation_and_denial_preserve_the_pending_scene() {
        let scene = composition::new();
        let list = [primitive::rectangle(0, 0, 100, 100, 0xc4d2e3); 335];
        for code in [0_u64, 1, 2, 5, 6, 7, 8, u64::from(u32::MAX)] {
            let mut queue = scene_queue::new((code << 32) | 3);
            assert_eq!(queue.provider(), 0);
            assert_eq!(queue.readback_mode(), 0);
            assert_eq!(queue.present(&scene, &list, |_| panic!()), Ok(false));
        }
        for code in [3, 4] {
            let mut queue = scene_queue::new((code << 32) | 0x8d01103c);
            assert_eq!(queue.present(&scene, &[], |_| panic!()), Ok(false));
            assert_eq!(queue.provider(), code as i64);
            let mut calls = 0;
            assert_eq!(
                queue.present(&scene, &list, |_| {
                    calls += 1;
                    Ok(calls == 1)
                }),
                Ok(false)
            );
            assert_eq!(calls, 2);
            assert_eq!(queue.provider(), 0);
            assert_eq!(queue.readback_mode(), 7);
            assert_eq!(queue.present(&scene, &list, |_| panic!()), Ok(false));
            let mut row = [0u8; 3072];
            scene.paint(1, &list, &mut row);
            assert_eq!(&row[..3], &[0xc4, 0xd2, 0xe3]);
        }
    }

    #[test]
    fn transport_errors_and_bad_local_lengths_never_signal_cpu_retry() {
        let mut queue = scene_queue::new(3 << 32);
        let mut scene = composition::new();
        assert_eq!(
            queue.present(&scene, &[primitive::empty], |_| Err(())),
            Err(())
        );
        assert_eq!(
            queue.present(&scene, &[primitive::empty; capacity + 1], |_| panic!()),
            Err(())
        );
        assert!(scene.begin(2, 0, 0, 1, 1, 255));
        assert_eq!(
            queue.present(&scene, &[primitive::empty], |_| panic!()),
            Err(())
        );
    }

    #[test]
    fn queue_chunk_limits_and_blur_after_last_group() {
        let mut scene = composition::new();
        let list: Vec<_> = (0..capacity)
            .map(|i| primitive::rectangle(0, 0, 1, 1, i as i64))
            .collect();
        assert!(scene.blur_before_next_group());
        for n in [333, 334, 335, capacity] {
            let packets = chunks(&scene, &list[..n]);
            assert_eq!(packets.len(), n.div_ceil(334));
            for (i, bytes) in packets.iter().enumerate() {
                let count = (n - i * 334).min(334);
                assert_eq!(bytes.len(), 40 + count * record_size);
                assert_eq!(&bytes[16..20], &[0; 4]);
                assert_eq!(&bytes[20..24], &((i * 334) as u32).to_le_bytes());
                assert_eq!(&bytes[24..28], &(count as u32).to_le_bytes());
                assert_eq!(&bytes[28..40], &[0; 12]);
                assert_eq!(&bytes[40..52], &list[i * 334].record());
            }
        }
        for i in 0..24 {
            assert!(scene.begin(i, 0, 0, 10, 10, 255));
        }
        let packets = chunks(&scene, &list);
        assert_eq!(packets.len(), 6);
        assert_eq!(packets[5].len(), 40 + 146 * record_size);
        #[cfg(target_os = "linux")]
        {
            let records: Vec<_> = packets
                .iter()
                .flat_map(|b| b[40..].iter().copied())
                .collect();
            let (copy, ops) = composition::decode_scene(capacity, 24, 1, &records).unwrap();
            assert_eq!(packets, chunks(&copy, &ops));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn empty_negative_spans_keep_their_layer_position_without_inverted_bounds() {
        let mut scene = composition::new();
        let ops = [primitive::rectangle(0, 0, 100, 100, 0xff0000)];
        assert!(scene.begin(0, 80, 80, -10, -20, 255));
        let packets = chunks(&scene, &ops);
        let (copy, list) = composition::decode_scene(1, 1, 0, &packets[0][40..]).unwrap();
        assert_eq!(copy.groups[1].right, 80);
        assert_eq!(copy.groups[1].bottom, 80);
        let mut row = [255; 3072];
        copy.paint(80, &list, &mut row);
        assert_eq!(row, [0; 3072]);
    }

    #[test]
    fn ember_tide_rejects_late_or_layered_commands_before_submitting_any_chunk() {
        let tide = primitive::ember_tide(511, 1);
        let mut scene = composition::new();
        let mut queue = scene_queue::new(3 << 32);
        let mut list = [primitive::empty; 335];
        list[334] = tide;
        assert_eq!(queue.present(&scene, &list, |_| panic!()), Err(()));
        list[0] = tide;
        assert_eq!(queue.present(&scene, &list, |_| panic!()), Err(()));
        assert!(scene.begin(0, 0, 0, 1024, 768, 255));
        assert_eq!(queue.present(&scene, &[tide], |_| panic!()), Err(()));
        assert_eq!(queue.provider(), 3);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn ember_tide_requires_one_canonical_opaque_base_record() {
        let tide = primitive::ember_tide(-1, 2);
        assert_eq!(tide.record(), [255, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 4]);
        assert_eq!(
            primitive::ember_tide(512, -1).record(),
            primitive::ember_tide(0, 0).record()
        );
        let mut scene = composition::new();
        assert!(scene.begin(1, 0, 0, 10, 10, 128));
        let ops = [tide, primitive::rectangle(0, 0, 10, 10, 0xff0000)];
        let packets = chunks(&scene, &ops);
        let records = &packets[0][40..];
        let (copy, list) = composition::decode_scene(2, 1, 0, records).unwrap();
        assert_eq!(chunks(&copy, &list), packets);

        for (at, invalid) in [(1, 2), (1, 255), (2, 2), (3, 255)] {
            let mut bad = tide.record();
            bad[at] = invalid;
            assert!(composition::decode_scene(1, 0, 0, &bad).is_none());
        }
        for at in 5..11 {
            let mut bad = tide.record();
            bad[at] = 1;
            assert!(composition::decode_scene(1, 0, 0, &bad).is_none());
        }
        let mut explicit = records.to_vec();
        explicit[0] = 0;
        assert!(composition::decode_scene(2, 1, 0, &explicit).is_none());
        for first in [ops[1], tide] {
            let repeated = [first.record(), tide.record()].concat();
            assert!(composition::decode_scene(2, 0, 0, &repeated).is_none());
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn ember_tide_palette_round_trips_and_rejects_noncanonical_wire_values() {
        let copper = primitive::ember_tide(311, 1).record();
        for id in [i64::MIN, -1, 0, 3, 65537, i64::MAX] {
            assert_eq!(primitive::ember_tide_palette(311, 1, id).record(), copper);
        }
        for id in 0..=2 {
            let mut expected = copper;
            expected[4] = id as u8;
            let op = primitive::ember_tide_palette(311, 1, id);
            assert_eq!(op.record(), expected);
            let (scene, list) = composition::decode_scene(1, 0, 0, &expected).unwrap();
            assert_eq!(chunks(&scene, &list), chunks(&scene, &[op]));
        }
        for id in [i16::MIN, -1, 3, 255, 256, i16::MAX] {
            let mut bad = copper;
            bad[4..6].copy_from_slice(&id.to_le_bytes());
            assert!(composition::decode_scene(1, 0, 0, &bad).is_none());
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn host_reconstructs_cropped_corners_packed_lights_and_empty_foreground() {
        let mut scene = composition::new();
        let ops = [
            primitive::empty,
            primitive::rectangle(-23, -75, 1200, 970, 0xabbacb),
            primitive::rounded(-199, -199, 200, 200, 100, 0xfa3222),
            primitive::rounded(1023, 767, 900, 900, 127, 0x100),
            primitive::stroke(1000, -32768, -10, 32767, 123456),
            primitive::gradient(-3, 55, 4096, 1, 0x400, 255),
            primitive::edge_wash(0xab0123, 255, 99),
            primitive::character(973, 16, 96, 0x1100, 126),
        ];
        assert!(scene.begin(1, -10, -1, 800, 780, 88));
        assert!(scene.begin(1, 50, 30, 1024, 900, 255));
        assert!(scene.blur_before_next_group());
        assert!(scene.begin(ops.len(), 0, 0, 0, 5, 0));
        let packets = chunks(&scene, &ops);
        let (copy, list) = composition::decode_scene(ops.len(), 3, 3, &packets[0][40..]).unwrap();
        assert_eq!(chunks(&copy, &list), packets);
        assert_eq!(copy.blur, 3);
        assert_eq!(copy.count, 4);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn host_rejects_invalid_dimensions_order_and_noncanonical_records() {
        let mut scene = composition::new();
        assert!(scene.begin(1, 11, 3, 6, 7, 255));
        assert!(scene.begin(1, 5, 7, 8, 9, 255));
        let glyph = primitive::character(8, 10, 16, 0x554433, 65);
        let body = chunks(&scene, &[glyph]).pop().unwrap();
        let records = &body[40..];
        assert!(composition::decode_scene(1, 2, 0, records).is_some());
        for (ops, layers, blur) in [
            (usize::MAX, 2, 0),
            (1, usize::MAX, 0),
            (1, 2, 3),
            (1, 1, 0),
            (0, 3, 0),
        ] {
            assert!(composition::decode_scene(ops, layers, blur, records).is_none());
        }
        assert!(composition::decode_scene(1, 2, 0, &records[..35]).is_none());
        for (at, replacement) in [
            (0, 2),
            (6, 1),
            (7, 4),
            (9, 3),
            (11, 1),
            (12, 0),
            (28, 7),
            (28, 97),
            (30, 0),
            (35, 4),
            (35, 31),
            (35, 127),
            (35, 128),
        ] {
            let mut broken = records.to_vec();
            broken[at] = replacement;
            assert!(
                composition::decode_scene(1, 2, 0, &broken).is_none(),
                "offset {at}"
            );
        }
        let mut invalid = primitive::edge_wash(0xffccaa, 115, 45).record();
        invalid[6] = 100;
        assert!(composition::decode_scene(1, 0, 0, &invalid).is_none());
    }
}
