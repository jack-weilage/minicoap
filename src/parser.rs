use crate::error::CoapParseError;
use crate::{Code, MessageType, OptionNumber, VERSION};

type ParseResult<T> = core::result::Result<T, CoapParseError>;

/// The delta and length of an option of which at least one has an extension, and what follows.
#[cold]
fn read_extensions(delta: u8, length: u8, mut bytes: &[u8]) -> ParseResult<(u16, usize, &[u8])> {
    if delta == 15 {
        return Err(CoapParseError::InvalidOptionDelta);
    }
    if length == 15 {
        return Err(CoapParseError::InvalidOptionLength);
    }

    // Check both extensions for truncation before checking for numeric overflow.
    let delta = read_field(delta, &mut bytes)?;
    let length = read_field(length, &mut bytes)?;
    let delta = u16::try_from(delta).map_err(|_| CoapParseError::InvalidOptionDelta)?;
    let length = usize::try_from(length).map_err(|_| CoapParseError::InvalidOptionLength)?;
    Ok((delta, length, bytes))
}

// The caller rejects reserved nibbles before consuming either extension.
fn read_field(nibble: u8, bytes: &mut &[u8]) -> ParseResult<u32> {
    match nibble {
        13 => {
            let (ext, rest) = bytes.split_first().ok_or(CoapParseError::MessageTooShort)?;
            *bytes = rest;
            Ok(13 + u32::from(*ext))
        }
        14 => {
            let (ext, rest) = bytes
                .split_first_chunk::<2>()
                .ok_or(CoapParseError::MessageTooShort)?;
            *bytes = rest;
            Ok(269 + u32::from(u16::from_be_bytes(*ext)))
        }
        _ => Ok(nibble.into()),
    }
}

/// The fixed start of a CoAP message.
///
/// [`Message::parse`] gives all of this and more. Parse the header alone to answer a message that
/// could not be parsed: the sender of a Confirmable message expects a Reset, which has to carry
/// the message ID.
///
/// ```
/// use minicoap::{Header, Message};
///
/// // A Confirmable GET, cut off inside an option.
/// let datagram = [0x40, 0x01, 0x12, 0x34, 0xb4, b't'];
/// assert!(Message::parse(&datagram).is_err());
///
/// let reset = Header::parse(&datagram)?.reject();
/// assert_eq!(reset, Some([0x70, 0x00, 0x12, 0x34]));
/// # Ok::<(), minicoap::CoapParseError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
pub struct Header {
    /// Message type (Confirmable, Non-confirmable, Acknowledgement, Reset)
    pub message_type: MessageType,
    /// Message code (method for requests, response code for responses)
    pub code: Code,
    /// Message ID for duplicate detection and message correlation
    pub message_id: u16,
}

impl Header {
    /// Parse the header of a CoAP message. Whatever follows it is not looked at.
    pub fn parse(buffer: &[u8]) -> ParseResult<Self> {
        let [first, code, id @ ..] = buffer
            .first_chunk::<4>()
            .ok_or(CoapParseError::MessageTooShort)?;

        let version = first >> 6;
        if version != VERSION {
            return Err(CoapParseError::UnknownVersion(version));
        }
        let message_type = match (first >> 4) & 0b11 {
            0 => MessageType::Confirmable,
            1 => MessageType::NonConfirmable,
            2 => MessageType::Acknowledgement,
            _ => MessageType::Reset,
        };

        Ok(Self {
            message_type,
            code: Code::from(*code),
            message_id: u16::from_be_bytes(*id),
        })
    }

    /// The Reset to send for a message that cannot be processed, or `None` if it is to be ignored.
    ///
    /// Only a Confirmable message has to be answered. This is also the answer to a ping.
    ///
    /// Source: [RFC 7252 4.2](https://datatracker.ietf.org/doc/html/rfc7252#section-4.2),
    /// [RFC 7252 4.3](https://datatracker.ietf.org/doc/html/rfc7252#section-4.3)
    pub fn reject(&self) -> Option<[u8; 4]> {
        if self.message_type != MessageType::Confirmable {
            return None;
        }

        let first = (VERSION << 6) | (u8::from(MessageType::Reset) << 4);
        let [hi, lo] = self.message_id.to_be_bytes();
        Some([first, Code::EMPTY.into(), hi, lo])
    }
}

/// Parsed CoAP message representation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
pub struct Message<'a> {
    /// Message type (Confirmable, Non-confirmable, Acknowledgement, Reset)
    pub message_type: MessageType,
    /// Token bytes for request/response matching
    pub token: &'a [u8],
    /// Message code (method for requests, response code for responses)
    pub code: Code,
    /// Message ID for duplicate detection and message correlation
    pub message_id: u16,
    /// Collection of options in the message
    pub options: CoapOptions<'a>,
    /// Payload data, which is empty if there is none
    pub payload: &'a [u8],
}

impl<'a> Message<'a> {
    /// Parse a CoAP message from a byte buffer
    pub fn parse(buffer: &'a [u8]) -> ParseResult<Self> {
        let Header {
            message_type,
            code,
            message_id,
        } = Header::parse(buffer)?;

        let token_len = (buffer[0] & 0x0F) as usize;
        if token_len > 8 {
            return Err(CoapParseError::InvalidTokenLength(token_len));
        }

        // An Empty message is the 4-byte header and nothing else: no token, options or payload
        // (RFC 7252 section 4.1).
        if code.is_empty() && (token_len != 0 || buffer.len() > 4) {
            return Err(CoapParseError::EmptyMessageWithData);
        }

        if buffer.len() < 4 + token_len {
            return Err(CoapParseError::MessageTooShort);
        }

        let token = &buffer[4..4 + token_len];

        let body = &buffer[4 + token_len..];
        let mut cursor = CoapOptions { data: body }.into_iter();
        let payload = loop {
            match cursor.data {
                [] => break cursor.data,
                [0xff] => return Err(CoapParseError::PayloadMarkerWithoutPayload),
                [0xff, payload @ ..] => break payload,
                _ => {
                    cursor.try_next_option()?;
                }
            }
        };
        let options = CoapOptions {
            data: body
                .get(..body.len() - cursor.data.len())
                .ok_or(CoapParseError::MessageTooShort)?,
        };

        Ok(Message {
            message_type,
            token,
            code,
            message_id,
            options,
            payload,
        })
    }

    /// Check if this message is a request
    pub fn is_request(&self) -> bool {
        self.code.is_request()
    }

    /// Check if this message is a response
    pub fn is_response(&self) -> bool {
        self.code.is_response()
    }

    /// Check if this message is empty (code 0.00)
    pub fn is_empty(&self) -> bool {
        self.code.is_empty()
    }
}

/// Collection of CoAP options
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct CoapOptions<'a> {
    data: &'a [u8],
}

impl<'a> IntoIterator for CoapOptions<'a> {
    type Item = CoapOption<'a>;
    type IntoIter = OptionIterator<'a>;

    fn into_iter(self) -> Self::IntoIter {
        OptionIterator {
            data: self.data,
            current_option_number: 0,
        }
    }
}

impl<'a> IntoIterator for &CoapOptions<'a> {
    type Item = CoapOption<'a>;
    type IntoIter = OptionIterator<'a>;

    fn into_iter(self) -> Self::IntoIter {
        (*self).into_iter()
    }
}

/// A single CoAP option
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct CoapOption<'a> {
    /// Option number
    pub number: OptionNumber,
    /// Option value bytes
    pub value: &'a [u8],
}

impl<'a> CoapOption<'a> {
    /// Interpret the option value as an unsigned integer (up to 8 bytes)
    pub fn as_uint(&self) -> Option<u64> {
        match self.value.len() {
            0 => Some(0),
            1 => Some(self.value[0] as u64),
            2 => Some(u16::from_be_bytes([self.value[0], self.value[1]]) as u64),
            3 => Some(u32::from_be_bytes([0, self.value[0], self.value[1], self.value[2]]) as u64),
            4 => Some(u32::from_be_bytes([
                self.value[0],
                self.value[1],
                self.value[2],
                self.value[3],
            ]) as u64),
            5 => Some(u64::from_be_bytes([
                0,
                0,
                0,
                self.value[0],
                self.value[1],
                self.value[2],
                self.value[3],
                self.value[4],
            ])),
            6 => Some(u64::from_be_bytes([
                0,
                0,
                self.value[0],
                self.value[1],
                self.value[2],
                self.value[3],
                self.value[4],
                self.value[5],
            ])),
            7 => Some(u64::from_be_bytes([
                0,
                self.value[0],
                self.value[1],
                self.value[2],
                self.value[3],
                self.value[4],
                self.value[5],
                self.value[6],
            ])),
            8 => Some(u64::from_be_bytes([
                self.value[0],
                self.value[1],
                self.value[2],
                self.value[3],
                self.value[4],
                self.value[5],
                self.value[6],
                self.value[7],
            ])),
            _ => None,
        }
    }

    /// Interpret the option value as a UTF-8 string
    pub fn as_str(&self) -> Result<&'a str, core::str::Utf8Error> {
        core::str::from_utf8(self.value)
    }

    /// Check if this option is critical
    pub fn is_critical(&self) -> bool {
        self.number.is_critical()
    }

    /// Check if this option is unsafe to forward
    pub fn is_unsafe(&self) -> bool {
        self.number.is_unsafe()
    }

    /// Check if this option should not be part of the cache key
    pub fn is_no_cache_key(&self) -> bool {
        self.number.is_no_cache_key()
    }
}

/// Iterator over CoAP options
pub struct OptionIterator<'a> {
    data: &'a [u8],
    current_option_number: u16,
}

impl<'a> OptionIterator<'a> {
    #[inline]
    fn try_next_option(&mut self) -> ParseResult<CoapOption<'a>> {
        let (&first, rest) = self
            .data
            .split_first()
            .ok_or(CoapParseError::MessageTooShort)?;
        let (delta, length) = (first >> 4, first & 15);
        // Nearly every option is small enough to have no extensions.
        let (delta, length, rest) = if delta < 13 && length < 13 {
            (delta.into(), length.into(), rest)
        } else {
            read_extensions(delta, length, rest)?
        };
        let number = self
            .current_option_number
            .checked_add(delta)
            .ok_or(CoapParseError::InvalidOptionDelta)?;
        let (value, remaining) = rest
            .split_at_checked(length)
            .ok_or(CoapParseError::MessageTooShort)?;
        self.data = remaining;
        self.current_option_number = number;
        Ok(CoapOption {
            number: number.into(),
            value,
        })
    }
}

impl<'a> Iterator for OptionIterator<'a> {
    type Item = CoapOption<'a>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        // Public iterators only contain options already validated by Message::parse.
        self.try_next_option().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MessageBuilder, OptionNumber};

    extern crate alloc;
    use alloc::vec::Vec;

    #[test]
    fn parse_simple_get_request() {
        let mut buffer = [0; 128];

        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .header(MessageType::Confirmable, Code::GET)
            .unwrap()
            .message_id(0x1234)
            .no_token()
            .no_payload()
            .build();

        let message = Message::parse(packet).unwrap();

        assert_eq!(message.message_type, MessageType::Confirmable);
        assert_eq!(message.code, Code::GET);
        assert_eq!(message.message_id, 0x1234);
        assert_eq!(message.token, &[]);
        assert!(message.payload.is_empty());
        assert!(message.is_request());
        assert!(!message.is_response());
        assert!(!message.is_empty());
    }

    #[test]
    fn parse_request_with_token() {
        let mut buffer = [0; 128];
        let token = [0x12, 0x34, 0x56, 0x78];

        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .header(MessageType::Confirmable, Code::GET)
            .unwrap()
            .message_id(0xABCD)
            .token(&token)
            .unwrap()
            .no_payload()
            .build();

        let message = Message::parse(packet).unwrap();

        assert_eq!(message.token, &token);
        assert_eq!(message.message_id, 0xABCD);
    }

    #[test]
    fn parse_request_with_payload() {
        let mut buffer = [0; 128];
        let payload_data = b"Hello, CoAP!";

        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .header(MessageType::NonConfirmable, Code::POST)
            .unwrap()
            .message_id(0x0001)
            .no_token()
            .payload(payload_data)
            .unwrap()
            .build();

        let message = Message::parse(packet).unwrap();

        assert_eq!(message.message_type, MessageType::NonConfirmable);
        assert_eq!(message.payload, payload_data);
    }

    #[test]
    fn parse_request_with_options() {
        let mut buffer = [0; 128];

        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .header(MessageType::Confirmable, Code::GET)
            .unwrap()
            .message_id(0x5678)
            .no_token()
            .option(OptionNumber::URI_PATH, b"temperature")
            .unwrap()
            .option(OptionNumber::URI_PATH, b"sensor")
            .unwrap()
            .option(OptionNumber::ACCEPT, &[0])
            .unwrap()
            .no_payload()
            .build();

        let message = Message::parse(packet).unwrap();

        let options: Vec<_> = message.options.into_iter().collect();
        assert_eq!(options.len(), 3);

        assert_eq!(options[0].number, OptionNumber::URI_PATH);
        assert_eq!(options[0].value, b"temperature");

        assert_eq!(options[1].number, OptionNumber::URI_PATH);
        assert_eq!(options[1].value, b"sensor");

        assert_eq!(options[2].number, OptionNumber::ACCEPT);
        assert_eq!(options[2].value, &[0]);
    }

    #[test]
    fn parse_option_find() {
        let mut buffer = [0; 128];

        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .header(MessageType::Confirmable, Code::GET)
            .unwrap()
            .message_id(0x0001)
            .no_token()
            .option(OptionNumber::URI_PATH, b"test")
            .unwrap()
            .option(OptionNumber::CONTENT_FORMAT, &[0])
            .unwrap()
            .no_payload()
            .build();

        let message = Message::parse(packet).unwrap();

        let uri_path = message
            .options
            .into_iter()
            .find(|opt| opt.number == OptionNumber::URI_PATH)
            .map(|opt| opt.value);
        assert_eq!(uri_path, Some(&b"test"[..]));

        let content_format = message
            .options
            .into_iter()
            .find(|opt| opt.number == OptionNumber::CONTENT_FORMAT)
            .map(|opt| opt.value);
        assert_eq!(content_format, Some(&[0][..]));

        let missing = message
            .options
            .into_iter()
            .find(|opt| opt.number == OptionNumber::MAX_AGE)
            .map(|opt| opt.value);
        assert_eq!(missing, None);
    }

    #[test]
    fn parse_option_find_all() {
        let mut buffer = [0; 128];

        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .header(MessageType::Confirmable, Code::GET)
            .unwrap()
            .message_id(0x0001)
            .no_token()
            .option(OptionNumber::URI_PATH, b"api")
            .unwrap()
            .option(OptionNumber::URI_PATH, b"v1")
            .unwrap()
            .option(OptionNumber::URI_PATH, b"resource")
            .unwrap()
            .no_payload()
            .build();

        let message = Message::parse(packet).unwrap();

        let paths: Vec<_> = message
            .options
            .into_iter()
            .filter(|opt| opt.number == OptionNumber::URI_PATH)
            .map(|opt| opt.value)
            .collect();
        assert_eq!(paths.len(), 3);
        assert_eq!(paths[0], b"api");
        assert_eq!(paths[1], b"v1");
        assert_eq!(paths[2], b"resource");
    }

    #[test]
    fn parse_option_as_uint() {
        let mut buffer = [0; 128];

        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .header(MessageType::Confirmable, Code::GET)
            .unwrap()
            .message_id(0x0001)
            .no_token()
            .option(OptionNumber::MAX_AGE, &60u32.to_be_bytes())
            .unwrap()
            .option(OptionNumber::ACCEPT, &[0])
            .unwrap()
            .no_payload()
            .build();

        let message = Message::parse(packet).unwrap();

        let max_age_opt = message
            .options
            .into_iter()
            .find(|o| o.number == OptionNumber::MAX_AGE)
            .unwrap();
        assert_eq!(max_age_opt.as_uint(), Some(60));

        let accept_opt = message
            .options
            .into_iter()
            .find(|o| o.number == OptionNumber::ACCEPT)
            .unwrap();
        assert_eq!(accept_opt.as_uint(), Some(0));
    }

    #[test]
    fn parse_option_as_str() {
        let mut buffer = [0; 128];

        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .header(MessageType::Confirmable, Code::GET)
            .unwrap()
            .message_id(0x0001)
            .no_token()
            .option(OptionNumber::URI_PATH, b"hello")
            .unwrap()
            .no_payload()
            .build();

        let message = Message::parse(packet).unwrap();

        let uri_path_opt = message
            .options
            .into_iter()
            .find(|o| o.number == OptionNumber::URI_PATH)
            .unwrap();
        assert_eq!(uri_path_opt.as_str(), Ok("hello"));
    }

    #[test]
    fn parse_empty_message() {
        let mut buffer = [0; 128];

        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .empty(MessageType::Acknowledgement)
            .message_id(0xFFFF)
            .build();

        let message = Message::parse(packet).unwrap();

        assert_eq!(message.code, Code::EMPTY);
        assert!(message.is_empty());
        assert!(!message.is_request());
        assert!(!message.is_response());
    }

    #[test]
    fn parse_empty_message_with_token_is_rejected() {
        // Code 0.00 with a 1-byte token. RFC 7252 section 4.1 requires a zero token length.
        let result = Message::parse(&[0x41, 0x00, 0x12, 0x34, 0xAA]);
        assert_eq!(result, Err(CoapParseError::EmptyMessageWithData));

        // The token length alone is enough, even when the token bytes are missing.
        let result = Message::parse(&[0x41, 0x00, 0x12, 0x34]);
        assert_eq!(result, Err(CoapParseError::EmptyMessageWithData));
    }

    #[test]
    fn parse_empty_message_with_data_is_rejected() {
        let result = Message::parse(&[0x40, 0x00, 0x12, 0x34, 0xAA]);
        assert_eq!(result, Err(CoapParseError::EmptyMessageWithData));
    }

    #[test]
    fn only_confirmable_messages_are_rejected_with_a_reset() {
        for (first, reset) in [
            (0x40, Some([0x70, 0x00, 0xab, 0xcd])),
            (0x50, None),
            (0x60, None),
            (0x70, None),
        ] {
            let header = Header::parse(&[first, 0x01, 0xab, 0xcd, 0xf0]).unwrap();
            assert_eq!(header.reject(), reset);
        }

        let ping = Header::parse(&[0x40, 0x00, 0xab, 0xcd]).unwrap();
        let reset = ping.reject().unwrap();
        let reset = Message::parse(&reset).unwrap();
        assert_eq!(reset.message_type, MessageType::Reset);
        assert_eq!(reset.message_id, 0xabcd);
    }

    #[test]
    fn parse_message_too_short() {
        let buffer = [0x40, 0x01, 0x00];
        let result = Message::parse(&buffer);
        assert!(matches!(result, Err(CoapParseError::MessageTooShort)));
    }

    #[test]
    fn parse_invalid_token_length() {
        let buffer = [0x4F, 0x01, 0x00, 0x00];
        let result = Message::parse(&buffer);
        assert!(matches!(
            result,
            Err(CoapParseError::InvalidTokenLength(15))
        ));
    }

    #[test]
    fn parse_unknown_version() {
        let buffer = [0x00, 0x01, 0x00, 0x00];
        let result = Message::parse(&buffer);
        assert!(matches!(result, Err(CoapParseError::UnknownVersion(0))));
    }

    /// Extended option delta 65535 encodes as delta nibble 14 plus 65535.
    /// Reconstructing the delta (`ext + 269`) overflows `u16`.
    #[test]
    fn option_delta_extension_overflow_is_rejected() {
        let packet = [
            0x40, 0x01, 0x00, 0x00, // ver=1, CON, tkl=0, GET, msgid=0
            0xE0, 0xFF, 0xFF, // delta=14, length=0, extended delta = 65535
        ];

        match Message::parse(&packet) {
            Err(CoapParseError::InvalidOptionDelta) => {}
            Ok(message) => {
                let _ = message.options.into_iter().count();
                panic!("overflowing option delta was accepted");
            }
            Err(other) => panic!("unexpected error: {other}"),
        }
    }

    /// Each delta fits in `u16`, but the running option number does not.
    #[test]
    fn cumulative_option_number_overflow_is_rejected() {
        let packet = [
            0x40, 0x01, 0x00, 0x00, // header
            0xE0, 0xFE, 0xF2, // delta = 65266 + 269 = 65535, empty value
            0x10, // delta = 1; 65535 + 1 does not fit in an option number
        ];

        match Message::parse(&packet) {
            Err(CoapParseError::InvalidOptionDelta) => {}
            Ok(message) => {
                let _ = message.options.into_iter().count();
                panic!("overflowing option number was accepted");
            }
            Err(other) => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn malformed_option_error_precedence() {
        // A reserved length takes precedence over a missing delta extension.
        assert_eq!(
            Message::parse(&[0x40, 1, 0, 0, 0xef]),
            Err(CoapParseError::InvalidOptionLength)
        );
        // A missing length extension takes precedence over an overflowing delta.
        assert_eq!(
            Message::parse(&[0x40, 1, 0, 0, 0xed, 0xff, 0xff]),
            Err(CoapParseError::MessageTooShort)
        );
    }

    #[test]
    fn option_number_u16_max_is_accepted() {
        let packet = [
            0x40, 0x01, 0x00, 0x00, // header
            0xE0, 0xFE, 0xF2, // delta = 65266 + 269 = 65535, empty value
        ];

        let message = Message::parse(&packet).unwrap();
        let opt = message.options.into_iter().next().unwrap();
        assert_eq!(u16::from(opt.number), u16::MAX);
        assert!(message.options.into_iter().nth(1).is_none());
    }

    #[test]
    fn parse_content_format() {
        let mut buffer = [0; 128];

        use crate::ContentFormat;

        // Test with TextPlain (0)
        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .header(MessageType::Confirmable, Code::POST)
            .unwrap()
            .message_id(0x0001)
            .no_token()
            .option(OptionNumber::CONTENT_FORMAT, &[0])
            .unwrap()
            .no_payload()
            .build();

        let message = Message::parse(packet).unwrap();
        let content_format_opt = message
            .options
            .into_iter()
            .find(|opt| opt.number == OptionNumber::CONTENT_FORMAT)
            .unwrap();

        assert_eq!(content_format_opt.as_uint(), Some(0));
        let cf: ContentFormat = (content_format_opt.as_uint().unwrap() as u16).into();
        assert_eq!(cf, ContentFormat::TEXT_PLAIN);

        // Test with ApplicationJson (50)
        let mut buffer = [0; 128];
        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .header(MessageType::Confirmable, Code::POST)
            .unwrap()
            .message_id(0x0001)
            .no_token()
            .option(OptionNumber::CONTENT_FORMAT, &[50])
            .unwrap()
            .no_payload()
            .build();

        let message = Message::parse(packet).unwrap();
        let content_format_opt = message
            .options
            .into_iter()
            .find(|opt| opt.number == OptionNumber::CONTENT_FORMAT)
            .unwrap();

        assert_eq!(content_format_opt.as_uint(), Some(50));
        let cf: ContentFormat = (content_format_opt.as_uint().unwrap() as u16).into();
        assert_eq!(cf, ContentFormat::APPLICATION_JSON);

        // Test with unknown content format
        let mut buffer = [0; 128];
        let packet = MessageBuilder::new(&mut buffer)
            .unwrap()
            .header(MessageType::Confirmable, Code::POST)
            .unwrap()
            .message_id(0x0001)
            .no_token()
            .option(OptionNumber::CONTENT_FORMAT, &[99])
            .unwrap()
            .no_payload()
            .build();

        let message = Message::parse(packet).unwrap();
        let content_format_opt = message
            .options
            .into_iter()
            .find(|opt| opt.number == OptionNumber::CONTENT_FORMAT)
            .unwrap();

        assert_eq!(content_format_opt.as_uint(), Some(99));
        let cf: ContentFormat = (content_format_opt.as_uint().unwrap() as u16).into();
        assert_eq!(cf, ContentFormat::new(99));
    }
}
