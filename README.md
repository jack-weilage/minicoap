# `minicoap`

A tiny, `no_std`, zero-copy Rust library for parsing and building CoAP (Constrained Application Protocol) messages.

## Features

- `no_std` compatible
- Zero-copy message parsing
- Type-safe message builder with compile-time state checking
- Support for all common CoAP message types, request/response codes, and options
- Block-wise transfers in buffers you provide
- Optional `defmt` support for embedded debugging
- Named CoAP codes for building and parsing, with support for extension codes

## Specifications

- [RFC 7252](https://datatracker.ietf.org/doc/html/rfc7252): The Constrained Application Protocol (CoAP)
- [RFC 7959](https://datatracker.ietf.org/doc/html/rfc7959): Block-Wise Transfers in the Constrained Application Protocol (CoAP)
- [RFC 7967](https://datatracker.ietf.org/doc/html/rfc7967): Constrained Application Protocol (CoAP) Option for No Server Response
- [RFC 8132](https://datatracker.ietf.org/doc/html/rfc8132): PATCH and FETCH Methods for the Constrained Application Protocol (CoAP)
- [RFC 9175](https://datatracker.ietf.org/doc/html/rfc9175): CoAP: Echo, Request-Tag, and Token Processing

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
minicoap = "0.3"
```

For embedded debugging with `defmt`:

```toml
[dependencies]
minicoap = { version = "0.3", features = ["defmt"] }
```

## Usage

These examples use the upcoming 0.4 API. For the published 0.3 API, see the
[0.3 documentation](https://docs.rs/minicoap/0.3.0/minicoap/).

### Building Messages

Build a confirmable GET for `/temperature/sensor` in a caller-owned buffer.

```rust
use minicoap::{CoapBuildError, MessageBuilder, MessageType, OptionNumber, RequestCode};

fn main() -> Result<(), CoapBuildError> {
    let mut buffer = [0u8; 128];
    let packet = MessageBuilder::new(&mut buffer)?
        .request(MessageType::Confirmable, RequestCode::Get)
        .message_id(0x1234)
        .token(&[1, 2, 3, 4])?
        .option(OptionNumber::URI_PATH, b"temperature")?
        .option(OptionNumber::URI_PATH, b"sensor")?
        .no_payload()
        .build();

    assert_eq!(&packet[..4], &[0x44, 0x01, 0x12, 0x34]);
    Ok(())
}
```

### Parsing Messages

The token, option values, and payload borrow from the received datagram.

```rust
use minicoap::{Code, ContentFormat, Message, OptionNumber};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Content response with a zero-length Content-Format value (text/plain).
    let received = [0x60, 0x45, 0x12, 0x34, 0xc0, 0xff, b'O', b'K'];
    let message = Message::parse(&received)?;

    match message.code {
        Code::CONTENT => {}
        code => return Err(format!("expected content, received {code}").into()),
    }

    for option in message.options {
        match option.number {
            OptionNumber::URI_PATH => println!("URI path segment: {}", option.as_str()?),
            OptionNumber::CONTENT_FORMAT => {
                let value = option.as_uint().ok_or("invalid integer option")?;
                let format = ContentFormat::from(u16::try_from(value)?);
                assert_eq!(format, ContentFormat::TEXT_PLAIN);
            }
            _ => {}
        }
    }
    assert_eq!(message.payload, b"OK");
    Ok(())
}
```

### Working with Options

Append options in ascending number order. To add repeated options in a loop,
keep the builder returned by each call.

```rust
use minicoap::{CoapBuildError, MessageBuilder, MessageType, OptionNumber, RequestCode};

fn main() -> Result<(), CoapBuildError> {
    let mut buffer = [0; 128];
    let mut builder = MessageBuilder::new(&mut buffer)?
        .request(MessageType::Confirmable, RequestCode::Get)
        .message_id(1)
        .no_token()
        .option(OptionNumber::ETAG, &[1, 2, 3, 4])?;

    for segment in ["api", "v1"] {
        builder = builder.option_string(OptionNumber::URI_PATH, segment)?;
    }
    let packet = builder.option_uint(OptionNumber::ACCEPT, 50u16)?.no_payload().build();
    assert!(packet.ends_with(&[50]));
    Ok(())
}
```

### Response Codes

Build a text response to a tokenless confirmable GET with message ID `0x1234`.

```rust
use minicoap::{CoapBuildError, ContentFormat, MessageBuilder, MessageType, OptionNumber, ResponseCode};

fn main() -> Result<(), CoapBuildError> {
    let mut buffer = [0; 128];
    let response = MessageBuilder::new(&mut buffer)?
        .response(MessageType::Acknowledgement, ResponseCode::Content)
        .message_id(0x1234)
        .no_token()
        .option_uint(OptionNumber::CONTENT_FORMAT, ContentFormat::TEXT_PLAIN)?
        .payload(b"Hello, CoAP!")?
        .build();

    assert!(response.ends_with(b"Hello, CoAP!"));
    Ok(())
}
```

### Block-wise transfers

A body that is too large for one message is sent in blocks. `Block` is the value of a
Block1 or Block2 option, and `BlockAssembler` puts received blocks together in a buffer.

This server sends a file in blocks of up to 256 bytes, or smaller if the client asks for it.

```rust
use minicoap::{
    Block, BlockSize, CoapBuildError, Message, MessageBuilder, MessageType, OptionNumber,
    ResponseCode,
};

fn send_file<'a>(
    request: &Message,
    file: &[u8],
    buffer: &'a mut [u8],
) -> Result<&'a [u8], CoapBuildError> {
    let wanted = request
        .options
        .into_iter()
        .find(|option| option.number == OptionNumber::BLOCK2);
    let part = match wanted {
        None => Block::first(BlockSize::B256).slice(file),
        Some(option) => option
            .as_block()
            .and_then(|block| block.with_size(block.size().min(BlockSize::B256)))
            .and_then(|block| block.slice(file)),
    };

    let response = MessageBuilder::new(buffer)?;
    let Some((block, payload)) = part else {
        return Ok(response
            .response(MessageType::Acknowledgement, ResponseCode::BadRequest)
            .message_id(request.message_id)
            .token(request.token)?
            .no_payload()
            .build());
    };
    Ok(response
        .response(MessageType::Acknowledgement, ResponseCode::Content)
        .message_id(request.message_id)
        .token(request.token)?
        .option_uint(OptionNumber::BLOCK2, block)?
        .payload(payload)?
        .build())
}
```

### Rejecting messages

A Confirmable message that cannot be parsed is answered with a Reset.

```rust
use minicoap::{Header, Message};

fn receive(datagram: &[u8]) -> Option<[u8; 4]> {
    match Message::parse(datagram) {
        Ok(_) => None, // Handle the message here.
        Err(_) => Header::parse(datagram).ok()?.reject(),
    }
}

// The option is cut off.
assert_eq!(receive(&[0x40, 0x01, 0x12, 0x34, 0xb4]), Some([0x70, 0x00, 0x12, 0x34]));
```

### Migrating from 0.3

`OptionNumber` and `ContentFormat` are now types with named constants, like `Code`.
Write `OptionNumber::URI_PATH` for `OptionNumber::UriPath`, and `OptionNumber::new(65000)`
for `OptionNumber::UnknownOption(65000)` or `ContentFormat::Unknown(65000)`. To match
any other number, use a binding in place of the `UnknownOption(n)` pattern.

`payload(&[])` now builds a message without a payload, so `CoapBuildError` no longer has
`PayloadMarkerWithoutPayload`.

`header()` now gives an error for code 0.00, so add a `?` after it. Use `empty()` or
`ping()` for Empty messages. `no_token()` cannot fail anymore, so remove its `?`.

The builder now takes anything that converts to an `OptionNumber` or a `Code`, not to a `u16`
or a `u8`. Constants and plain numbers stay as they are. A type of your own needs a `From`
for the new type.

`Message::payload` is now a slice, which is empty for a message without a payload. Write
`msg.payload` for `msg.payload.unwrap_or(&[])`, and `!msg.payload.is_empty()` for
`msg.payload.is_some()`.

`Version` and `Message::version` are removed. There is only version 1, and `Message::parse`
still returns `CoapParseError::UnknownVersion` for any other.

The builder state `NeedsBuffer` is removed. `MessageBuilder::new` gives `NeedsHeader` as before.

`Message` can gain fields in later releases. Add `..` to patterns that take it apart.

`Message::code` now holds a `Code`. Compare it directly with a named constant
such as `Code::GET`, or use `u8::from(msg.code)` when you need the wire byte.
`coap_code!` gives a `Code` too, so comparisons such as `msg.code == coap_code!(0, 02)`
stay as they are.
Replace `msg.code_class()` with `msg.code.class()` and `msg.code_detail()` with
`msg.code.detail()`.

Formatting `msg.code` with `{}` still compiles but now gives `2.05` where it gave `69`.
Check logs and other output that depend on the number.

Matches on `RequestCode` and `ResponseCode` need a fallback arm, because later releases
can add codes.

## License

This project is dual-licensed under MIT or Apache-2.0.
