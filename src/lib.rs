#![doc = include_str!("../README.md")]
#![no_std]
#![deny(clippy::cargo, missing_docs)]
#![warn(clippy::all)]
// CoAP codes are conventionally written `c.dd` (2.05, 4.04), so `coap_code!(2, 05)` is intentional.
#![allow(clippy::zero_prefixed_literal)]

mod builder;
mod code;
mod content_format;
pub(crate) mod error;
mod option_number;
mod parser;
mod typed_code;

pub use builder::MessageBuilder;
#[doc(hidden)]
pub use builder::{
    Complete, NeedsBuffer, NeedsEmptyMessageId, NeedsHeader, NeedsMessageId, NeedsPayload,
    NeedsToken,
};
pub use code::Code;
pub use content_format::ContentFormat;
pub use error::{CoapBuildError, CoapParseError};
pub use option_number::OptionNumber;
pub use parser::{CoapOption, CoapOptions, Header, Message, OptionIterator};
pub use typed_code::{RequestCode, ResponseCode};

#[macro_export]
/// A [`Code`] from its class and detail, checked at compile time.
///
/// ```
/// use minicoap::{Code, coap_code};
///
/// assert_eq!(coap_code!(4, 04), Code::NOT_FOUND);
/// ```
macro_rules! coap_code {
    ($class:expr, $detail:expr) => {{
        const CLASS: u8 = $class;
        const DETAIL: u8 = $detail;

        const {
            assert!(CLASS <= 0b111, "CoAP class must be between 0 and 7");
            assert!(DETAIL <= 0b11111, "CoAP detail must be between 0 and 31");
        };

        $crate::Code::new((CLASS << 5) | DETAIL)
    }};
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
/// CoAP specification version
pub enum Version {
    /// Version 1 ([RFC 7252](https://datatracker.ietf.org/doc/html/rfc7252))
    V1 = 0b01,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
/// CoAP message type
pub enum MessageType {
    /// Some messages require an acknowledgement. These messages are called "Confirmable". When no
    /// packets are lost, each Confirmable message elicits exactly one return message of type
    /// [`Acknowledgement`](MessageType::Acknowledgement) or type [`Reset`](MessageType::Reset).
    ///
    /// Source: [RFC 7252 1.2](https://datatracker.ietf.org/doc/html/rfc7252#section-1.2)
    Confirmable = 0,
    /// Some other messages do not require an acknowledgement. This is particularly true for
    /// messages that are repeated regularly for application requirements, such as repeated readings
    /// from a sensor.
    ///
    /// Source: [RFC 7252 1.2](https://datatracker.ietf.org/doc/html/rfc7252#section-1.2)
    NonConfirmable = 1,
    /// An Acknowledgement message acknowledges that a specific Confirmable message arrived. By
    /// itself, an Acknowledgement message does not indicate success or failure of any request
    /// encapsulated in the Confirmable message, but the Acknowledgement message may also carry a
    /// Piggybacked Response.
    ///
    /// Source: [RFC 7252 1.2](https://datatracker.ietf.org/doc/html/rfc7252#section-1.2)
    Acknowledgement = 2,
    /// A Reset message indicates that a specific message (Confirmable or Non-confirmable) was
    /// received, but some context is missing to properly process it. This condition is usually
    /// caused when the receiving node has rebooted and has forgotten some state that would be
    /// required to interpret the message. Provoking a Reset message (e.g., by sending an Empty
    /// Confirmable message) is also useful as an inexpensive check of the liveness of an endpoint
    /// ("CoAP ping").
    ///
    /// Source: [RFC 7252 1.2](https://datatracker.ietf.org/doc/html/rfc7252#section-1.2)
    Reset = 3,
}

impl From<Version> for u8 {
    fn from(version: Version) -> Self {
        version as u8
    }
}

impl From<MessageType> for u8 {
    fn from(message_type: MessageType) -> Self {
        message_type as u8
    }
}
