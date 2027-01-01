# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0](https://github.com/jack-weilage/minicoap/compare/v0.3.0...v0.4.0) - 2027-01-01

### Breaking changes

- The builder state `NeedsBuffer` is removed. `MessageBuilder::new()` gives a builder in the state `NeedsHeader` as before.
- `Version` and `Message::version` are removed. `Message::parse()` still returns `CoapParseError::UnknownVersion` for a version other than 1.
- `Message::payload` is a `&[u8]` instead of an `Option<&[u8]>`, and is empty for a message without a payload. Remove the `unwrap()`, and replace `is_some()` with `!is_empty()`.
- `option()`, `option_string()` and `option_uint()` take `impl Into<OptionNumber>` instead of `impl Into<u16>`, and `header()` takes `impl Into<Code>` instead of `impl Into<u8>`. Constants, `u16` option numbers and `u8` codes work as before. To pass a type of your own, implement `From<YourType>` for `OptionNumber` or `Code`.
- `Message` is non-exhaustive, so that fields can be added later. Add `..` to patterns that take it apart.
- `coap_code!` gives a `Code` instead of a `u8`. Comparisons such as `msg.code == coap_code!(0, 02)` stay as they are. Use `u8::from(coap_code!(0, 02))` for the byte.
- `header()` returns a `Result`, with `CoapBuildError::EmptyCode` for code 0.00. Add a `?` after it, and use `empty()` or `ping()` for Empty messages. `no_token()` no longer returns a `Result`. Remove the `?` after it. `payload(&[])` builds a message without a payload, and `CoapBuildError::PayloadMarkerWithoutPayload` is removed.
- `RequestCode` and `ResponseCode` are non-exhaustive, so that codes can be added later. Add a fallback arm to matches on them.
- The variants of `OptionNumber` and `ContentFormat` are now constants. Write `OptionNumber::URI_PATH` for `OptionNumber::UriPath`, and `ContentFormat::APPLICATION_JSON` for `ContentFormat::ApplicationJson`. Replace `OptionNumber::UnknownOption(n)` and `ContentFormat::Unknown(n)` with `OptionNumber::new(n)` and `ContentFormat::new(n)`, or with a binding in a pattern.
- `Message::code` is a `Code` instead of a `u8`. Compare it with a constant such as `Code::GET`, or use `u8::from(msg.code)` for the byte. Formatting it with `{}` still compiles, but gives `2.05` instead of `69`. `Message::code_class()` and `Message::code_detail()` are removed. Use `msg.code.class()` and `msg.code.detail()`.

### Added

- add `Header`, to answer messages that cannot be parsed

### Changed

- [**breaking**] document the builder states, for functions that build part of a message
- [**breaking**] remove `Version`, which was always 1
- [**breaking**] make `Message::payload` a slice
- [**breaking**] refuse other types as option numbers and codes in the builder
- [**breaking**] leave room for new fields in `Message`
- [**breaking**] make `coap_code!` give a `Code`
- [**breaking**] add missing option numbers, content formats and response codes
- [**breaking**] make `OptionNumber` and `ContentFormat` plain numbers with named constants
- [**breaking**] use one `Code` type for parsing and building

### Fixed

- stop `coap_code!(4, 04)` from causing a Clippy warning
- [**breaking**] accept empty payloads, and refuse code 0.00 in `header()`

### Performance

- write short options and tokens faster on 64-bit processors
- build messages with fewer instructions and less stack
- read options faster

## [0.3.0](https://github.com/jack-weilage/minicoap/compare/v0.2.0...v0.3.0) - 2026-11-18

### Breaking changes

- Add a fallback arm to matches on CoapBuildError and CoapParseError. Handle OptionValueTooLong explicitly if your application needs to distinguish an unencodable option value.
- `empty()` and `ping()` no longer allow `token()`, `no_token()`, `option()` or `payload()`. Replace `.message_id(id).no_token()?.no_payload().build()` with `.message_id(id).build()`.
- adds `CoapBuildError::OptionValueTooLong`, returned for option values longer than 65804 bytes. Malformed packets with an overflowing option number now fail with `CoapParseError::InvalidOptionDelta` instead of parsing.

### Added

- [**breaking**] make build and parse errors non-exhaustive ([#14](https://github.com/jack-weilage/minicoap/pull/14))

### Fixed

- [**breaking**] make Empty messages header-only in the builder ([#10](https://github.com/jack-weilage/minicoap/pull/10))
- reject Empty messages that carry a token ([#9](https://github.com/jack-weilage/minicoap/pull/9))
- [**breaking**] eliminate panic sites in parser and builder ([#4](https://github.com/jack-weilage/minicoap/pull/4))

### Other

- update installation examples for 0.3 ([#15](https://github.com/jack-weilage/minicoap/pull/15))
- run README usage examples as doctests ([#13](https://github.com/jack-weilage/minicoap/pull/13))
- share option decoding between parsing and iteration ([#12](https://github.com/jack-weilage/minicoap/pull/12))
- show breaking-change notes in the changelog ([#11](https://github.com/jack-weilage/minicoap/pull/11))
- add PR checks and Dependabot ([#6](https://github.com/jack-weilage/minicoap/pull/6))

## [0.2.0](https://github.com/jack-weilage/minicoap/compare/v0.1.0...v0.2.0) - 2025-10-20

### Added

- Update IANA Expert Review CoAP Content-Formats
- Support RFC7967
- Support RFC9175

## [0.1.0](https://github.com/jack-weilage/minicoap/releases/tag/v0.1.0) - 2025-10-14

### Added

- *(ci)* Add release-plz workflow for automated releases
- Add utility method to measure the amount of remaining space in the buffer
- Support RFC8132
- Initial commit

### Fixed

- Ensure that options are always included in ascending order

### Other

- Improve documentation for errors
- Update README
- Code cleanup
