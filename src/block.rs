use crate::{CoapOption, ResponseCode, builder::write_bytes};

/// Size of the blocks in a block-wise transfer.
///
/// Sizes are ordered, so the smaller of two is `a.min(b)`.
///
/// Source: [RFC 7959 2.2](https://datatracker.ietf.org/doc/html/rfc7959#section-2.2)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
pub enum BlockSize {
    /// 16 bytes
    B16 = 0,
    /// 32 bytes
    B32 = 1,
    /// 64 bytes
    B64 = 2,
    /// 128 bytes
    B128 = 3,
    /// 256 bytes
    B256 = 4,
    /// 512 bytes
    B512 = 5,
    /// 1024 bytes
    B1024 = 6,
}

impl BlockSize {
    /// The size in bytes.
    pub const fn bytes(self) -> usize {
        16 << self as u8
    }
}

/// Value of a [`BLOCK1`](crate::OptionNumber::BLOCK1) or [`BLOCK2`](crate::OptionNumber::BLOCK2)
/// option: which part of a body a message carries, or asks for.
///
/// Block1 is about the body of a request, and Block2 about the body of a response. Read a block
/// with [`CoapOption::as_block`], and write it with
/// [`option_uint`](crate::MessageBuilder::option_uint).
///
/// # Sending a body
///
/// [`slice`](Self::slice) cuts a block out of a body, and [`next_block`](Self::next_block) moves
/// on. The receiver can ask for smaller blocks at any time:
///
/// ```
/// use minicoap::{Block, BlockSize};
///
/// let body = [7; 300];
/// let (sent, payload) = Block::first(BlockSize::B128).slice(&body).unwrap();
/// assert_eq!((sent.number(), sent.more(), payload.len()), (0, true, 128));
///
/// // The answer has a Block1 option that asks for 32 bytes. The 128 bytes sent are 4 of those.
/// let next = sent.next_block().unwrap().with_size(BlockSize::B32).unwrap();
/// let (sent, payload) = next.slice(&body).unwrap();
/// assert_eq!((sent.number(), sent.more(), payload.len()), (4, true, 32));
/// ```
///
/// # Receiving a body
///
/// [`BlockAssembler`] puts the blocks together. To get the next part of a response, send the
/// request again with the [`next_block`](Self::next_block) of the last one received.
///
/// Source: [RFC 7959 2](https://datatracker.ietf.org/doc/html/rfc7959#section-2)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Block {
    number: u32,
    more: bool,
    size: BlockSize,
}

impl Block {
    /// The highest block number, which has 20 bits.
    pub const MAX_NUMBER: u32 = (1 << 20) - 1;

    /// A block by its number, counted from 0 in blocks of the given size. `more` says whether
    /// others follow it, and is `false` when asking for a block.
    ///
    /// Returns `None` if the number is above [`MAX_NUMBER`](Self::MAX_NUMBER).
    pub const fn new(number: u32, more: bool, size: BlockSize) -> Option<Self> {
        if number > Self::MAX_NUMBER {
            return None;
        }

        Some(Self { number, more, size })
    }

    /// The first block of a body. Use it to start sending one, or to ask for one.
    pub const fn first(size: BlockSize) -> Self {
        Self {
            number: 0,
            more: false,
            size,
        }
    }

    /// The position in the body, counted in blocks of this size.
    pub const fn number(self) -> u32 {
        self.number
    }

    /// Whether more blocks follow. It has no meaning in a request for a block.
    pub const fn more(self) -> bool {
        self.more
    }

    /// The size of the blocks. The last block of a body can have another size.
    pub const fn size(self) -> BlockSize {
        self.size
    }

    /// The position in the body, in bytes.
    pub const fn offset(self) -> u32 {
        self.number * self.size.bytes() as u32
    }

    /// The block after this one, or `None` if the numbers are used up.
    ///
    /// Check [`more`](Self::more) first: this does not know where the body ends.
    pub const fn next_block(self) -> Option<Self> {
        Self::new(self.number + 1, false, self.size)
    }

    /// The block at the same position in the body, in blocks of another size.
    ///
    /// Returns `None` if no block of that size starts there, which only happens for a larger size,
    /// or if its number would be above [`MAX_NUMBER`](Self::MAX_NUMBER).
    pub const fn with_size(self, size: BlockSize) -> Option<Self> {
        let bytes = size.bytes() as u32;
        if !self.offset().is_multiple_of(bytes) {
            return None;
        }

        Self::new(self.offset() / bytes, self.more, size)
    }

    /// Cut this block out of a body. Gives the block to send, which says whether more follow, and
    /// its payload.
    ///
    /// Returns `None` if the body ends before this block. An empty body has one empty block.
    pub fn slice(self, body: &[u8]) -> Option<(Self, &[u8])> {
        let rest = body.get(usize::try_from(self.offset()).ok()?..)?;
        if rest.is_empty() && self.number > 0 {
            return None;
        }

        let (payload, more) = match rest.split_at_checked(self.size.bytes()) {
            Some((payload, after)) => (payload, !after.is_empty()),
            None => (rest, false),
        };
        Some((Self { more, ..self }, payload))
    }
}

impl From<Block> for u64 {
    fn from(block: Block) -> Self {
        (u64::from(block.number) << 4) | (u64::from(block.more) << 3) | block.size as u64
    }
}

impl CoapOption<'_> {
    /// Interpret the option value as a [`Block`], in a Block1 or Block2 option.
    ///
    /// Returns `None` if the value is longer than 3 bytes or has the reserved size 7. A request
    /// with such a value is answered with 4.00 (Bad Request).
    pub fn as_block(&self) -> Option<Block> {
        if self.value.len() > 3 {
            return None;
        }
        let value = u32::try_from(self.as_uint()?).ok()?;

        let size = match value & 0b111 {
            0 => BlockSize::B16,
            1 => BlockSize::B32,
            2 => BlockSize::B64,
            3 => BlockSize::B128,
            4 => BlockSize::B256,
            5 => BlockSize::B512,
            6 => BlockSize::B1024,
            _ => return None,
        };
        Block::new(value >> 4, value & 0b1000 != 0, size)
    }
}

/// Puts the blocks of a body together in a buffer.
///
/// This does not look at which transfer a block belongs to. Use one assembler for each, and check
/// what the blocks of a body have in common: the endpoint, the options of the request including
/// any [`REQUEST_TAG`](crate::OptionNumber::REQUEST_TAG), and the
/// [`ETAG`](crate::OptionNumber::ETAG) of the responses.
///
/// ```
/// use minicoap::{Block, BlockAssembler, BlockSize};
///
/// let mut buffer = [0; 64];
/// let mut assembler = BlockAssembler::new(&mut buffer);
///
/// let first = Block::new(0, true, BlockSize::B16).unwrap();
/// let last = Block::new(1, false, BlockSize::B16).unwrap();
/// assert_eq!(assembler.push(first, b"sixteen bytes, a"), Ok(None));
/// assert_eq!(
///     assembler.push(last, b"nd the rest"),
///     Ok(Some(b"sixteen bytes, and the rest".as_slice()))
/// );
/// ```
#[derive(Debug)]
pub struct BlockAssembler<'buf> {
    buffer: &'buf mut [u8],
    len: usize,
}

impl<'buf> BlockAssembler<'buf> {
    /// Assemble a body in `buffer`, which has to be large enough for all of it.
    pub fn new(buffer: &'buf mut [u8]) -> Self {
        Self { buffer, len: 0 }
    }

    /// Add a block. Gives the whole body after the last one, and `None` while more are to come.
    ///
    /// Blocks have to arrive in order. A block that arrives again changes nothing, except for the
    /// first one, which starts over.
    pub fn push(&mut self, block: Block, payload: &[u8]) -> Result<Option<&[u8]>, CoapBlockError> {
        // The size says nothing about the last block.
        if block.more && payload.len() != block.size.bytes() {
            return Err(CoapBlockError::WrongPayloadLength);
        }

        let offset = usize::try_from(block.offset()).map_err(|_| CoapBlockError::BodyTooLarge)?;
        if offset > self.len {
            return Err(CoapBlockError::MissingBlock);
        }

        let end =
            write_bytes(self.buffer, offset, payload).map_err(|_| CoapBlockError::BodyTooLarge)?;
        if offset == 0 || end > self.len {
            self.len = end;
        }

        if block.more {
            return Ok(None);
        }
        Ok(self.buffer.get(..end))
    }
}

/// Errors that can occur when assembling the blocks of a body.
///
/// Future releases may add variants. Include a fallback arm when matching this error.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum CoapBlockError {
    /// A block before this one is missing.
    MissingBlock,
    /// The body does not fit in the buffer.
    BodyTooLarge,
    /// More blocks follow, but the payload does not have the size of the block.
    WrongPayloadLength,
}

impl CoapBlockError {
    /// The code that tells a client why its block was refused.
    pub const fn response_code(self) -> ResponseCode {
        match self {
            Self::MissingBlock => ResponseCode::RequestEntityIncomplete,
            Self::BodyTooLarge => ResponseCode::RequestEntityTooLarge,
            Self::WrongPayloadLength => ResponseCode::BadRequest,
        }
    }
}

impl core::fmt::Display for CoapBlockError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::MissingBlock => write!(f, "A block before this one is missing"),
            Self::BodyTooLarge => write!(f, "Body too large for the buffer"),
            Self::WrongPayloadLength => write!(f, "Payload length is not the block size"),
        }
    }
}

impl core::error::Error for CoapBlockError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Code, Message, MessageBuilder, MessageType, OptionNumber, RequestCode};

    const SIZES: [BlockSize; 7] = [
        BlockSize::B16,
        BlockSize::B32,
        BlockSize::B64,
        BlockSize::B128,
        BlockSize::B256,
        BlockSize::B512,
        BlockSize::B1024,
    ];

    fn block(number: u32, more: bool, size: BlockSize) -> Block {
        Block::new(number, more, size).unwrap()
    }

    fn parse(value: &[u8]) -> Option<Block> {
        let number = OptionNumber::BLOCK1;
        CoapOption { number, value }.as_block()
    }

    #[test]
    fn values_have_the_wire_format_of_the_rfc() {
        // NUM << 4 | M << 3 | SZX, without leading zeros.
        assert_eq!(parse(&[]), Some(Block::first(BlockSize::B16)));
        assert_eq!(parse(&[0x0e]), Some(block(0, true, BlockSize::B1024)));
        assert_eq!(parse(&[0x41]), Some(block(4, false, BlockSize::B32)));
        assert_eq!(parse(&[0x01, 0x0b]), Some(block(16, true, BlockSize::B128)));
        assert_eq!(
            parse(&[0xff, 0xff, 0xfe]),
            Some(block(Block::MAX_NUMBER, true, BlockSize::B1024))
        );

        assert_eq!(parse(&[0x07]), None, "reserved size");
        assert_eq!(parse(&[0, 0, 0, 0]), None, "too long");
    }

    #[test]
    fn every_size_survives_a_message() {
        for (index, size) in SIZES.into_iter().enumerate() {
            assert_eq!(size.bytes(), 1 << (index + 4));

            for number in [0, 1, 15, 16, 4095, 4096, Block::MAX_NUMBER] {
                for more in [false, true] {
                    let sent = block(number, more, size);
                    let mut buffer = [0; 16];
                    let packet = MessageBuilder::new(&mut buffer)
                        .unwrap()
                        .request(MessageType::Confirmable, RequestCode::Get)
                        .message_id(1)
                        .no_token()
                        .option_uint(OptionNumber::BLOCK2, sent)
                        .unwrap()
                        .no_payload()
                        .build();

                    let message = Message::parse(packet).unwrap();
                    let option = message.options.into_iter().next().unwrap();
                    assert_eq!(option.as_block(), Some(sent));
                }
            }
        }
    }

    #[test]
    fn numbers_end_at_20_bits() {
        let last = block(Block::MAX_NUMBER, true, BlockSize::B1024);

        assert_eq!(
            Block::new(Block::MAX_NUMBER + 1, false, BlockSize::B16),
            None
        );
        assert_eq!(last.offset(), 0x3fff_fc00);
        assert_eq!(last.next_block(), None);
        assert_eq!(last.with_size(BlockSize::B512), None);
    }

    #[test]
    fn another_size_keeps_the_position() {
        let third = block(3, true, BlockSize::B64);

        assert_eq!(
            third.with_size(BlockSize::B16),
            Some(block(12, true, BlockSize::B16))
        );
        assert_eq!(third.with_size(BlockSize::B128), None, "starts inside one");
        assert_eq!(
            block(4, false, BlockSize::B64).with_size(BlockSize::B128),
            Some(block(2, false, BlockSize::B128))
        );
    }

    #[test]
    fn slices_end_with_the_body() {
        let body = [1; 32];
        let first = Block::first(BlockSize::B16);

        assert_eq!(
            first.slice(&body),
            Some((block(0, true, BlockSize::B16), &body[..16]))
        );
        // A body that fills its last block does not have an empty one after it.
        let second = first.next_block().unwrap();
        assert_eq!(second.slice(&body), Some((second, &body[16..])));
        assert_eq!(second.next_block().unwrap().slice(&body), None);
        assert_eq!(block(9, false, BlockSize::B16).slice(&body), None);

        assert_eq!(first.slice(&[]), Some((first, [].as_slice())));
    }

    #[test]
    fn smaller_blocks_from_the_middle_of_an_upload() {
        // RFC 7959 section 3.2, figure 8: the server answers the first 128 bytes by asking for 32.
        let mut body = [0; 210];
        for (index, byte) in body.iter_mut().enumerate() {
            *byte = index as u8;
        }
        let mut buffer = [0; 210];
        let mut assembler = BlockAssembler::new(&mut buffer);

        let mut next = Block::first(BlockSize::B128);
        for expected in [
            block(0, true, BlockSize::B128),
            block(4, true, BlockSize::B32),
            block(5, true, BlockSize::B32),
            block(6, false, BlockSize::B32),
        ] {
            let (sent, payload) = next.slice(&body).unwrap();
            assert_eq!(sent, expected);

            let whole = assembler.push(sent, payload).unwrap();
            assert_eq!(whole, (!sent.more()).then_some(body.as_slice()));
            next = sent
                .next_block()
                .and_then(|block| block.with_size(BlockSize::B32))
                .unwrap();
        }
    }

    #[test]
    fn repeated_blocks_change_nothing_and_the_first_starts_over() {
        let mut buffer = [0; 48];
        let mut assembler = BlockAssembler::new(&mut buffer);
        let [first, second] = [0, 1].map(|number| block(number, true, BlockSize::B16));
        let last = block(2, false, BlockSize::B16);

        assert_eq!(assembler.push(first, &[1; 16]), Ok(None));
        assert_eq!(assembler.push(second, &[2; 16]), Ok(None));
        assert_eq!(assembler.push(second, &[2; 16]), Ok(None));
        for _ in 0..2 {
            let body = assembler.push(last, &[3; 4]).unwrap().unwrap();
            assert_eq!(body.len(), 36);
            assert_eq!((body[15], body[16], body[32]), (1, 2, 3));
        }

        assert_eq!(assembler.push(first, &[4; 16]), Ok(None));
        assert_eq!(
            assembler.push(last, &[3; 4]),
            Err(CoapBlockError::MissingBlock)
        );
    }

    #[test]
    fn blocks_that_cannot_be_used_are_refused() {
        let mut buffer = [0; 24];
        let mut assembler = BlockAssembler::new(&mut buffer);
        let first = block(0, true, BlockSize::B16);
        let second = block(1, true, BlockSize::B16);

        let refused = [
            assembler.push(second, &[0; 16]).unwrap_err(),
            assembler.push(first, &[0; 15]).unwrap_err(),
            assembler.push(first, &[0; 17]).unwrap_err(),
        ];
        assert_eq!(assembler.push(first, &[0; 16]), Ok(None));
        let too_large = assembler.push(second, &[0; 16]).unwrap_err();

        assert_eq!(refused[0], CoapBlockError::MissingBlock);
        assert_eq!(refused[1], CoapBlockError::WrongPayloadLength);
        assert_eq!(refused[2], CoapBlockError::WrongPayloadLength);
        assert_eq!(too_large, CoapBlockError::BodyTooLarge);
        assert_eq!(
            Code::from(too_large.response_code()),
            Code::REQUEST_ENTITY_TOO_LARGE
        );

        // What was there before the refused block is still good.
        let last = block(1, false, BlockSize::B16);
        assert_eq!(assembler.push(last, &[0; 8]).unwrap().unwrap().len(), 24);
    }

    #[test]
    fn a_last_block_can_be_larger_than_its_size() {
        // RFC 7959 section 2.3: the size does not govern the payload if no more blocks follow.
        let mut buffer = [0; 64];
        let mut assembler = BlockAssembler::new(&mut buffer);
        let only = Block::first(BlockSize::B16);

        assert_eq!(assembler.push(only, &[5; 40]), Ok(Some([5; 40].as_slice())));
    }
}
