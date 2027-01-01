use core::marker::PhantomData;

use crate::{Code, MessageType, OptionNumber, VERSION, error::CoapBuildError};

type BuilderResult<'buf, T> = core::result::Result<MessageBuilder<'buf, T>, CoapBuildError>;

/// Converts an unsigned integer to minimal byte representation (big-endian, no leading zeros).
/// According to RFC 7252 Section 3.2, 0 is represented as an empty slice.
/// Returns a tuple of (byte array, start index) where the meaningful bytes are from start..8.
fn uint_to_minimal_bytes(value: u64) -> ([u8; 8], usize) {
    if value == 0 {
        return ([0; 8], 8); // Empty slice: start at end
    }

    let bytes = value.to_be_bytes();
    // Count leading zero bytes
    let leading_zeros = (value.leading_zeros() / 8) as usize;

    (bytes, leading_zeros)
}

/// Extra bytes that follow an option's header nibble. No indexing: each variant has a fixed size.
enum ExtBytes {
    None,
    One(u8),
    Two([u8; 2]),
}

fn encode_delta(delta: u16) -> (u8, ExtBytes) {
    match delta {
        0..=12 => (delta as u8, ExtBytes::None),
        13..=268 => (13, ExtBytes::One((delta - 13) as u8)),
        // `delta` is a `u16`, so `delta - 269` always fits in the 16-bit extension.
        _ => (14, ExtBytes::Two((delta - 269).to_be_bytes())),
    }
}

fn encode_length(len: usize) -> Result<(u8, ExtBytes), CoapBuildError> {
    match len {
        0..=12 => Ok((len as u8, ExtBytes::None)),
        13..=268 => Ok((13, ExtBytes::One((len - 13) as u8))),
        // Lengths above 268 are `u16 + 269`. Anything larger cannot be encoded.
        269.. => {
            let Some(ext) = u16::try_from(len - 269).ok() else {
                return Err(CoapBuildError::OptionValueTooLong(len));
            };
            Ok((14, ExtBytes::Two(ext.to_be_bytes())))
        }
    }
}

/// Copy `N` to `2 * N` bytes as the first `N` and the last `N`, which can overlap. Returns
/// whether `src` has such a length.
fn copy_ends<const N: usize>(dest: &mut [u8], src: &[u8]) -> bool {
    if src.len() > 2 * N || src.len() != dest.len() {
        return false;
    }
    let (Some(first), Some(last)) = (src.first_chunk::<N>(), src.last_chunk()) else {
        return false;
    };
    if let Some(slot) = dest.first_chunk_mut() {
        *slot = *first;
    }
    if let Some(slot) = dest.last_chunk_mut::<N>() {
        *slot = *last;
    }
    true
}

/// Copy `src` into `buf` at `offset`. Returns the offset just past the written bytes.
fn write_bytes(buf: &mut [u8], offset: usize, src: &[u8]) -> Result<usize, CoapBuildError> {
    let end = offset
        .checked_add(src.len())
        .ok_or(CoapBuildError::BufferTooSmall)?;
    let Some(dest) = buf.get_mut(offset..end) else {
        return Err(CoapBuildError::BufferTooSmall);
    };
    // The loop becomes a call to memcpy, which is slow for a few bytes. Small processors keep it:
    // many cannot move several bytes at once from any address.
    let copied = cfg!(target_pointer_width = "64")
        && (copy_ends::<4>(dest, src) || copy_ends::<2>(dest, src) || copy_ends::<1>(dest, src));
    if !copied {
        for (slot, byte) in dest.iter_mut().zip(src) {
            *slot = *byte;
        }
    }
    Ok(end)
}

fn write_ext(buf: &mut [u8], offset: usize, ext: &ExtBytes) -> Result<usize, CoapBuildError> {
    match ext {
        ExtBytes::None => Ok(offset),
        ExtBytes::One(byte) => write_bytes(buf, offset, &[*byte]),
        ExtBytes::Two(bytes) => write_bytes(buf, offset, bytes),
    }
}

/// State for constructing the header.
pub struct NeedsHeader;
/// State for adding the message ID.
pub struct NeedsMessageId;
/// State for adding the message ID to an Empty message, which completes it.
pub struct NeedsEmptyMessageId;
/// State for adding the token and setting the token length.
pub struct NeedsToken;
/// State for adding options and/or payload.
pub struct NeedsPayload;
/// State for completing the packet.
pub struct Complete;

/// Builder for CoAP messages.
///
/// `State` is the next step, so that the compiler refuses steps that are missing or out of order.
/// Name it to write a function for a part of the message:
///
/// ```
/// use minicoap::{CoapBuildError, MessageBuilder, NeedsPayload, OptionNumber};
///
/// fn sensor_path<'buf>(
///     message: MessageBuilder<'buf, NeedsPayload>,
///     name: &str,
/// ) -> Result<MessageBuilder<'buf, NeedsPayload>, CoapBuildError> {
///     message
///         .option(OptionNumber::URI_PATH, b"sensors")?
///         .option_string(OptionNumber::URI_PATH, name)
/// }
/// ```
pub struct MessageBuilder<'buf, State> {
    buffer: &'buf mut [u8],
    offset: usize,
    last_option_number: u16,
    _state: PhantomData<State>,
}

impl<'buf, State> MessageBuilder<'buf, State> {
    fn into_state<Next>(self) -> MessageBuilder<'buf, Next> {
        MessageBuilder {
            buffer: self.buffer,
            offset: self.offset,
            last_option_number: self.last_option_number,
            _state: PhantomData,
        }
    }

    fn write_message_id(&mut self, id: u16) {
        if let Some([_, _, rest @ ..]) = self.buffer.first_chunk_mut::<4>() {
            *rest = id.to_be_bytes();
        }
        self.offset = 4;
    }

    /// Returns the remaining space in the buffer.
    pub fn remaining_buffer(&self) -> usize {
        self.buffer.len() - self.offset
    }
}

impl<'buf> MessageBuilder<'buf, NeedsHeader> {
    /// Create a new packet builder with the given buffer. The buffer must be at least 4 bytes long.
    pub fn new(buffer: &'buf mut [u8]) -> BuilderResult<'buf, NeedsHeader> {
        if buffer.len() < 4 {
            return Err(CoapBuildError::BufferTooSmall);
        }

        Ok(MessageBuilder {
            buffer,
            offset: 0,
            last_option_number: 0,
            _state: PhantomData,
        })
    }
}

impl<'buf> MessageBuilder<'buf, NeedsHeader> {
    /// Construct a header using an explicit wire code, for example when forwarding a message.
    /// Use [`request`](Self::request) or [`response`](Self::response) to enforce the code family.
    ///
    /// Pass a named [`Code`](crate::Code) such as [`Code::GET`](crate::Code::GET),
    /// a parsed [`Message::code`](crate::Message::code), or a raw wire byte.
    ///
    /// Returns [`CoapBuildError::EmptyCode`] for the code 0.00, which belongs to Empty messages.
    /// Use [`empty`](Self::empty) or [`ping`](Self::ping) for those.
    ///
    /// Nothing but a code is taken for one:
    ///
    /// ```compile_fail,E0277
    /// use minicoap::{MessageBuilder, MessageType};
    /// let mut buffer = [0; 4];
    /// MessageBuilder::new(&mut buffer).unwrap()
    ///     .header(MessageType::Confirmable, MessageType::Reset);
    /// ```
    pub fn header(
        self,
        msg_type: MessageType,
        code: impl Into<Code>,
    ) -> BuilderResult<'buf, NeedsMessageId> {
        let code = code.into();
        if code.is_empty() {
            return Err(CoapBuildError::EmptyCode);
        }

        Ok(self.start(msg_type, code))
    }

    fn start<Next>(mut self, msg_type: MessageType, code: Code) -> MessageBuilder<'buf, Next> {
        // `new` checked that the buffer holds the 4-byte header.
        // ver 0..2 | msg_type 2..4 | token_len 4..8 (set later)
        if let Some([first, second, ..]) = self.buffer.first_chunk_mut::<4>() {
            *first = (VERSION << 6) | (u8::from(msg_type) << 4);
            *second = code.into();
        }

        self.offset = 2;

        self.into_state()
    }

    /// Construct a request with a code from the corresponding family.
    ///
    /// ```compile_fail,E0308
    /// use minicoap::{MessageBuilder, MessageType, ResponseCode};
    /// let mut buffer = [0; 4];
    /// MessageBuilder::new(&mut buffer).unwrap()
    ///     .request(MessageType::Confirmable, ResponseCode::Content);
    /// ```
    pub fn request(
        self,
        msg_type: MessageType,
        code: crate::RequestCode,
    ) -> MessageBuilder<'buf, NeedsMessageId> {
        self.start(msg_type, code.into())
    }

    /// Construct a response with a code from the corresponding family.
    ///
    /// ```compile_fail,E0308
    /// use minicoap::{MessageBuilder, MessageType, RequestCode};
    /// let mut buffer = [0; 4];
    /// MessageBuilder::new(&mut buffer).unwrap()
    ///     .response(MessageType::Confirmable, RequestCode::Get);
    /// ```
    pub fn response(
        self,
        msg_type: MessageType,
        code: crate::ResponseCode,
    ) -> MessageBuilder<'buf, NeedsMessageId> {
        self.start(msg_type, code.into())
    }

    /// Construct an Empty message (code 0.00).
    ///
    /// An Empty message is the 4-byte header and nothing else (RFC 7252 section 4.1), so the
    /// only step left is the message ID:
    ///
    /// ```
    /// use minicoap::{MessageBuilder, MessageType};
    ///
    /// let mut buffer = [0u8; 16];
    /// let packet = MessageBuilder::new(&mut buffer)
    ///     .unwrap()
    ///     .empty(MessageType::Acknowledgement)
    ///     .message_id(0x1234)
    ///     .build();
    /// assert_eq!(packet, &[0x60, 0x00, 0x12, 0x34]);
    /// ```
    ///
    /// A token, options or a payload cannot be added:
    ///
    /// ```compile_fail
    /// use minicoap::{MessageBuilder, MessageType};
    ///
    /// let mut buffer = [0u8; 16];
    /// MessageBuilder::new(&mut buffer)
    ///     .unwrap()
    ///     .empty(MessageType::Acknowledgement)
    ///     .message_id(0x1234)
    ///     .no_token();
    /// ```
    pub fn empty(self, msg_type: MessageType) -> MessageBuilder<'buf, NeedsEmptyMessageId> {
        self.start(msg_type, Code::EMPTY)
    }

    /// Construct a ping: an Empty Confirmable message, which the peer answers with a Reset.
    pub fn ping(self) -> MessageBuilder<'buf, NeedsEmptyMessageId> {
        self.empty(MessageType::Confirmable)
    }
}

impl<'buf> MessageBuilder<'buf, NeedsEmptyMessageId> {
    /// Set the message ID. This completes an Empty message.
    pub fn message_id(mut self, id: u16) -> MessageBuilder<'buf, Complete> {
        self.write_message_id(id);
        self.into_state()
    }
}

impl<'buf> MessageBuilder<'buf, NeedsMessageId> {
    /// Set the message ID for the packet.
    pub fn message_id(mut self, id: u16) -> MessageBuilder<'buf, NeedsToken> {
        self.write_message_id(id);
        self.into_state()
    }
}

impl<'buf> MessageBuilder<'buf, NeedsToken> {
    /// Add a token of between 0 and 8 bytes.
    pub fn token(mut self, token: &[u8]) -> BuilderResult<'buf, NeedsPayload> {
        let token_len = token.len();
        if token_len > 8 {
            return Err(CoapBuildError::TokenTooLong(token_len));
        }

        // Update TKL in header.
        if let Some(first) = self.buffer.first_mut() {
            *first |= token_len as u8;
        }
        self.offset = write_bytes(self.buffer, self.offset, token)?;

        Ok(self.into_state())
    }

    /// Skip adding a token (uses a zero-length token)
    pub fn no_token(self) -> MessageBuilder<'buf, NeedsPayload> {
        self.into_state()
    }
}

impl<'buf> MessageBuilder<'buf, NeedsPayload> {
    /// Add an option to the packet, by its [`OptionNumber`] or a plain number.
    ///
    /// Nothing but an option number is taken for one:
    ///
    /// ```compile_fail,E0277
    /// use minicoap::{ContentFormat, MessageBuilder, RequestCode, MessageType};
    /// let mut buffer = [0; 16];
    /// MessageBuilder::new(&mut buffer).unwrap()
    ///     .request(MessageType::Confirmable, RequestCode::Get)
    ///     .message_id(1)
    ///     .no_token()
    ///     .option(ContentFormat::APPLICATION_JSON, b"");
    /// ```
    pub fn option(
        mut self,
        option_number: impl Into<OptionNumber>,
        value: &[u8],
    ) -> BuilderResult<'buf, NeedsPayload> {
        self.write_option(u16::from(option_number.into()), value)?;
        Ok(self)
    }

    // Apart from `option`, so that there is one copy of it that does not move the builder.
    fn write_option(&mut self, option_number: u16, value: &[u8]) -> Result<(), CoapBuildError> {
        if option_number < self.last_option_number {
            return Err(CoapBuildError::OptionNumberOutOfOrder);
        }

        let delta = option_number - self.last_option_number;
        let (delta_field, delta_ext) = encode_delta(delta);
        let (length_field, length_ext) = encode_length(value.len())?;

        // Fallible writes: a short buffer is `BufferTooSmall`, never an index panic.
        let header = [(delta_field << 4) | length_field];
        let mut cursor = write_bytes(self.buffer, self.offset, &header)?;
        cursor = write_ext(self.buffer, cursor, &delta_ext)?;
        cursor = write_ext(self.buffer, cursor, &length_ext)?;
        self.offset = write_bytes(self.buffer, cursor, value)?;

        self.last_option_number = option_number;

        Ok(())
    }

    /// Add an option with a UTF8 string value.
    pub fn option_string(
        self,
        option_number: impl Into<OptionNumber>,
        value: &str,
    ) -> BuilderResult<'buf, NeedsPayload> {
        self.option(option_number, value.as_bytes())
    }

    /// Add an option with an unsigned integer value.
    /// The integer will be encoded with minimal bytes according to RFC 7252 Section 3.2.
    /// The value 0 is encoded as an empty option value (zero-length).
    pub fn option_uint(
        self,
        option_number: impl Into<OptionNumber>,
        value: impl Into<u64>,
    ) -> BuilderResult<'buf, NeedsPayload> {
        let value = value.into();
        let (bytes, start) = uint_to_minimal_bytes(value);
        // `start` is at most 8. Index through `get` so the slice needs no bounds check.
        self.option(option_number, bytes.get(start..).unwrap_or(&[]))
    }

    /// Add a payload to the packet. An empty payload is the same as [`no_payload`](Self::no_payload).
    pub fn payload(mut self, payload: &[u8]) -> BuilderResult<'buf, Complete> {
        if payload.is_empty() {
            return Ok(self.no_payload());
        }

        let cursor = write_bytes(self.buffer, self.offset, &[0xFF])?;
        self.offset = write_bytes(self.buffer, cursor, payload)?;

        Ok(self.into_state())
    }

    /// Skips adding a payload to the packet.
    pub fn no_payload(self) -> MessageBuilder<'buf, Complete> {
        self.into_state()
    }
}

impl<'buf> MessageBuilder<'buf, Complete> {
    /// Build the packet.
    pub fn build(self) -> &'buf [u8] {
        self.buffer.get(..self.offset).unwrap_or(&[])
    }

    /// Returns the length of the packet.
    #[allow(
        clippy::len_without_is_empty,
        reason = "a complete message always has a 4-byte header, so it is never empty"
    )]
    pub fn len(&self) -> usize {
        self.offset
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn write_bytes_copies_every_length() {
        let src: [u8; 40] = core::array::from_fn(|index| index as u8 + 1);

        for len in 0..=src.len() {
            let mut buf = [0xee; 44];
            assert_eq!(write_bytes(&mut buf, 2, &src[..len]), Ok(2 + len));

            assert_eq!(buf[2..2 + len], src[..len]);
            assert!(
                buf[..2]
                    .iter()
                    .chain(&buf[2 + len..])
                    .all(|&byte| byte == 0xee)
            );
        }
    }

    #[test]
    fn test_no_token() -> Result<(), CoapBuildError> {
        let mut tx_buf = [0; 128];

        let packet = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::GET)?
            .message_id(0)
            .no_token()
            .no_payload()
            .build();

        assert_eq!(packet.len(), 4);
        assert_eq!(packet, &[0x40, 0x01, 0x00, 0x00]);

        Ok(())
    }

    #[test]
    fn test_empty_message_is_header_only() -> Result<(), CoapBuildError> {
        // Start from a dirty buffer: only the 4 header bytes may be written.
        let mut tx_buf = [0xAA; 8];

        let builder = MessageBuilder::new(&mut tx_buf)?
            .empty(MessageType::Reset)
            .message_id(0x1234);
        assert_eq!(builder.len(), 4);
        assert_eq!(builder.remaining_buffer(), 4);
        assert_eq!(builder.build(), &[0x70, 0x00, 0x12, 0x34]);
        assert_eq!(&tx_buf[4..], &[0xAA; 4]);

        Ok(())
    }

    #[test]
    fn test_ping() -> Result<(), CoapBuildError> {
        // The smallest buffer `new` accepts is exactly an Empty message.
        let mut tx_buf = [0; 4];

        let packet = MessageBuilder::new(&mut tx_buf)?
            .ping()
            .message_id(0xBEEF)
            .build();
        assert_eq!(packet, &[0x40, 0x00, 0xBE, 0xEF]);

        Ok(())
    }

    #[test]
    fn empty_code_outside_an_empty_message_is_an_error() {
        let mut tx_buf = [0; 8];

        let result = MessageBuilder::new(&mut tx_buf)
            .unwrap()
            .header(MessageType::Confirmable, Code::EMPTY);

        assert!(matches!(result, Err(CoapBuildError::EmptyCode)));
    }

    #[test]
    fn empty_payload_is_no_payload() -> Result<(), CoapBuildError> {
        // Exactly the header: there must be no payload marker.
        let mut tx_buf = [0; 4];

        let packet = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::POST)?
            .message_id(0x1234)
            .no_token()
            .payload(&[])?
            .build();

        assert_eq!(packet, &[0x40, 0x02, 0x12, 0x34]);
        Ok(())
    }

    #[test]
    fn test_uint_to_minimal_bytes() {
        // Test 0 - should be empty
        let (bytes, start) = uint_to_minimal_bytes(0);
        assert_eq!(&bytes[start..], &[]);

        // Test 1 - should be 1 byte
        let (bytes, start) = uint_to_minimal_bytes(1);
        assert_eq!(&bytes[start..], &[1]);

        // Test 255 - should be 1 byte
        let (bytes, start) = uint_to_minimal_bytes(255);
        assert_eq!(&bytes[start..], &[255]);

        // Test 256 - should be 2 bytes
        let (bytes, start) = uint_to_minimal_bytes(256);
        assert_eq!(&bytes[start..], &[1, 0]);

        // Test 65535 - should be 2 bytes
        let (bytes, start) = uint_to_minimal_bytes(65535);
        assert_eq!(&bytes[start..], &[255, 255]);

        // Test 65536 - should be 3 bytes
        let (bytes, start) = uint_to_minimal_bytes(65536);
        assert_eq!(&bytes[start..], &[1, 0, 0]);

        // Test max u32 - should be 4 bytes
        let (bytes, start) = uint_to_minimal_bytes(u32::MAX as u64);
        assert_eq!(&bytes[start..], &[255, 255, 255, 255]);

        // Test a large u64 value
        let (bytes, start) = uint_to_minimal_bytes(0x0102030405060708);
        assert_eq!(&bytes[start..], &[1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn test_token_header_bytes() -> Result<(), CoapBuildError> {
        let mut tx_buf = [0; 128];

        let packet = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::GET)?
            .message_id(0x1234)
            .token(&[1, 2, 3, 4])?
            .no_payload()
            .build();

        // TKL = 4 in the low nibble of byte 0; message ID and token follow the code.
        assert_eq!(packet, &[0x44, 0x01, 0x12, 0x34, 1, 2, 3, 4]);
        Ok(())
    }

    #[test]
    fn test_option_uint_zero() -> Result<(), CoapBuildError> {
        let mut tx_buf = [0; 128];

        let packet = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::GET)?
            .message_id(0x1234)
            .no_token()
            .option_uint(OptionNumber::ACCEPT, 0u8)?
            .no_payload()
            .build();

        // Parse the packet to verify
        use crate::parser::Message;
        let msg = Message::parse(packet).unwrap();
        let accept_opt = msg
            .options
            .into_iter()
            .find(|o| o.number == OptionNumber::ACCEPT)
            .unwrap();

        // RFC 7252 Section 3.2: 0 is represented as empty
        assert_eq!(accept_opt.value, &[]);
        assert_eq!(accept_opt.as_uint(), Some(0));

        Ok(())
    }

    #[test]
    fn test_option_uint_small_values() -> Result<(), CoapBuildError> {
        let mut tx_buf = [0; 128];

        let packet = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::GET)?
            .message_id(0x1234)
            .no_token()
            .option_uint(OptionNumber::MAX_AGE, 60u32)?
            .no_payload()
            .build();

        use crate::parser::Message;
        let msg = Message::parse(packet).unwrap();
        let max_age_opt = msg
            .options
            .into_iter()
            .find(|o| o.number == OptionNumber::MAX_AGE)
            .unwrap();

        assert_eq!(max_age_opt.as_uint(), Some(60));

        Ok(())
    }

    #[test]
    fn test_option_uint_various_types() -> Result<(), CoapBuildError> {
        let mut tx_buf = [0; 128];

        // Test with u8
        let packet = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::GET)?
            .message_id(0x1234)
            .no_token()
            .option_uint(OptionNumber::ACCEPT, 50u8)?
            .no_payload()
            .build();

        use crate::parser::Message;
        let msg = Message::parse(packet).unwrap();
        let opt = msg.options.into_iter().next().unwrap();
        assert_eq!(opt.as_uint(), Some(50));

        // Test with u16
        let mut tx_buf = [0; 128];
        let packet = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::GET)?
            .message_id(0x1234)
            .no_token()
            .option_uint(OptionNumber::URI_PORT, 8080u16)?
            .no_payload()
            .build();

        let msg = Message::parse(packet).unwrap();
        let opt = msg.options.into_iter().next().unwrap();
        assert_eq!(opt.as_uint(), Some(8080));

        // Test with u32
        let mut tx_buf = [0; 128];
        let packet = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::GET)?
            .message_id(0x1234)
            .no_token()
            .option_uint(OptionNumber::MAX_AGE, 86400u32)?
            .no_payload()
            .build();

        let msg = Message::parse(packet).unwrap();
        let opt = msg.options.into_iter().next().unwrap();
        assert_eq!(opt.as_uint(), Some(86400));

        Ok(())
    }

    #[test]
    fn test_option_uint_roundtrip() -> Result<(), CoapBuildError> {
        let test_values = [
            0u64, 1, 127, 128, 255, 256, 65535, 65536, 16777215, 16777216,
        ];

        for &value in &test_values {
            let mut tx_buf = [0; 128];
            let packet = MessageBuilder::new(&mut tx_buf)?
                .header(MessageType::Confirmable, Code::GET)?
                .message_id(0x1234)
                .no_token()
                .option_uint(OptionNumber::MAX_AGE, value)?
                .no_payload()
                .build();

            use crate::parser::Message;
            let msg = Message::parse(packet).unwrap();
            let opt = msg
                .options
                .into_iter()
                .find(|o| o.number == OptionNumber::MAX_AGE)
                .unwrap();

            assert_eq!(opt.as_uint(), Some(value), "Failed for value {}", value);
        }

        Ok(())
    }

    #[test]
    fn payload_that_fills_buffer_does_not_panic() -> Result<(), CoapBuildError> {
        let mut tx_buf = [0; 6];

        let packet = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::POST)?
            .message_id(0x10)
            .no_token()
            .payload(b"Z")?
            .build();

        assert_eq!(packet.len(), 6);
        assert_eq!(packet[5], b'Z');
        Ok(())
    }

    #[test]
    fn option_that_fills_buffer_does_not_panic() -> Result<(), CoapBuildError> {
        let mut tx_buf = [0; 6];

        let packet = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::GET)?
            .message_id(0x10)
            .no_token()
            .option(OptionNumber::URI_PATH, b"a")?
            .no_payload()
            .build();

        assert_eq!(packet.len(), 6);
        Ok(())
    }

    #[test]
    fn option_one_byte_past_buffer_is_an_error() -> Result<(), CoapBuildError> {
        let mut tx_buf = [0; 5];

        let result = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::GET)?
            .message_id(0x10)
            .no_token()
            .option(OptionNumber::URI_PATH, b"a");

        assert!(matches!(result, Err(CoapBuildError::BufferTooSmall)));
        Ok(())
    }

    #[test]
    fn extended_option_length_roundtrip() -> Result<(), CoapBuildError> {
        let mut tx_buf = [0; 512];
        let value = [0xABu8; 300];

        let packet = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::PUT)?
            .message_id(0x22)
            .no_token()
            .option(OptionNumber::URI_PATH, &value)?
            .no_payload()
            .build();

        use crate::parser::Message;
        let msg = Message::parse(packet).unwrap();
        let opt = msg.options.into_iter().next().unwrap();
        assert_eq!(opt.value, &value);
        Ok(())
    }

    #[test]
    fn option_value_above_spec_limit_is_an_error() -> Result<(), CoapBuildError> {
        extern crate alloc;
        use alloc::vec;

        let mut tx_buf = [0u8; 32];
        let value = vec![0u8; 269 + usize::from(u16::MAX) + 1];

        let result = MessageBuilder::new(&mut tx_buf)?
            .header(MessageType::Confirmable, Code::PUT)?
            .message_id(1)
            .no_token()
            .option(OptionNumber::URI_PATH, &value);

        assert!(matches!(
            result,
            Err(CoapBuildError::OptionValueTooLong(65805))
        ));
        Ok(())
    }
}
