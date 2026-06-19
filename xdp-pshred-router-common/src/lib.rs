#![no_std]

pub const NUM_PROPOSERS: u32 = 16;
pub const DEFAULT_UDP_PORT: u32 = 9000;

pub const SLOT_OFFSET: usize = 0;
pub const PROPOSER_INDEX_OFFSET: usize = 8;
pub const SHRED_INDEX_OFFSET: usize = 12;
pub const COMMITMENT_OFFSET: usize = 16;
pub const COMMITMENT_LEN: usize = 32;
pub const MIN_PSHRED_HEADER_LEN: usize = COMMITMENT_OFFSET + COMMITMENT_LEN;

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct PShredPrefix {
    pub slot: u64,
    pub proposer_index: u32,
    pub shred_index: u32,
}
