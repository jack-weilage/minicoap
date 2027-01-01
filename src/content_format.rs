/// CoAP Content-Format identifier.
///
/// The Content-Format Option indicates the representation format of the message payload.
/// The representation format is given as a numeric Content-Format identifier.
///
/// Use a named constant such as [`ContentFormat::APPLICATION_JSON`], or [`ContentFormat::new`] for
/// an identifier without one. All identifiers are listed in the
/// [CoAP Content-Formats registry](https://www.iana.org/assignments/core-parameters/core-parameters.xhtml#content-formats).
///
/// Source: [RFC 7252 5.10.3](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.3),
/// [RFC 7252 12.3](https://datatracker.ietf.org/doc/html/rfc7252#section-12.3)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(transparent)]
pub struct ContentFormat(u16);

impl ContentFormat {
    /// text/plain; charset=utf-8
    ///
    /// Source: [RFC 2046](https://datatracker.ietf.org/doc/html/rfc2046),
    /// [RFC 3676](https://datatracker.ietf.org/doc/html/rfc3676),
    /// [RFC 5147](https://datatracker.ietf.org/doc/html/rfc5147)
    pub const TEXT_PLAIN: Self = Self(0);
    /// application/cose; cose-type="cose-encrypt0"
    ///
    /// CBOR Object Signing and Encryption (COSE) - Encrypt0 message type.
    ///
    /// Source: [RFC 9052](https://datatracker.ietf.org/doc/html/rfc9052)
    pub const APPLICATION_COSE_ENCRYPT0: Self = Self(16);
    /// application/cose; cose-type="cose-mac0"
    ///
    /// CBOR Object Signing and Encryption (COSE) - Mac0 message type.
    ///
    /// Source: [RFC 9052](https://datatracker.ietf.org/doc/html/rfc9052)
    pub const APPLICATION_COSE_MAC0: Self = Self(17);
    /// application/cose; cose-type="cose-sign1"
    ///
    /// CBOR Object Signing and Encryption (COSE) - Sign1 message type.
    ///
    /// Source: [RFC 9052](https://datatracker.ietf.org/doc/html/rfc9052)
    pub const APPLICATION_COSE_SIGN1: Self = Self(18);
    /// application/ace+cbor
    ///
    /// Authentication and Authorization for Constrained Environments (ACE) in CBOR.
    ///
    /// Source: [RFC 9200](https://datatracker.ietf.org/doc/html/rfc9200)
    pub const APPLICATION_ACE_CBOR: Self = Self(19);
    /// image/gif
    ///
    /// Graphics Interchange Format.
    ///
    /// Source: <https://www.w3.org/Graphics/GIF/spec-gif89a.txt>
    pub const IMAGE_GIF: Self = Self(21);
    /// image/jpeg
    ///
    /// JPEG image format.
    ///
    /// Source: ISO/IEC 10918-5
    pub const IMAGE_JPEG: Self = Self(22);
    /// image/png
    ///
    /// Portable Network Graphics.
    ///
    /// Source: PNG Specification
    pub const IMAGE_PNG: Self = Self(23);
    /// application/link-format
    ///
    /// CoRE Link Format for resource discovery.
    ///
    /// Source: [RFC 6690](https://datatracker.ietf.org/doc/html/rfc6690)
    pub const APPLICATION_LINK_FORMAT: Self = Self(40);
    /// application/xml
    ///
    /// Extensible Markup Language.
    ///
    /// Source: [RFC 3023](https://datatracker.ietf.org/doc/html/rfc3023)
    pub const APPLICATION_XML: Self = Self(41);
    /// application/octet-stream
    ///
    /// Arbitrary binary data.
    ///
    /// Source: [RFC 2045](https://datatracker.ietf.org/doc/html/rfc2045),
    /// [RFC 2046](https://datatracker.ietf.org/doc/html/rfc2046)
    pub const APPLICATION_OCTET_STREAM: Self = Self(42);
    /// application/exi
    ///
    /// Efficient XML Interchange format.
    ///
    /// Source: Efficient XML Interchange (EXI) Format 1.0 (Second Edition), February 2014
    pub const APPLICATION_EXI: Self = Self(47);
    /// application/json
    ///
    /// JavaScript Object Notation.
    ///
    /// Source: [RFC 8259](https://datatracker.ietf.org/doc/html/rfc8259)
    pub const APPLICATION_JSON: Self = Self(50);
    /// application/json-patch+json
    ///
    /// This media type is used to describe a JSON document structure for expressing a sequence of
    /// operations to apply to a JSON document. It is suitable for use with the HTTP PATCH method
    /// and the CoAP PATCH and iPATCH methods.
    ///
    /// Source: [RFC 6902](https://datatracker.ietf.org/doc/html/rfc6902),
    /// [RFC 8132 6](https://datatracker.ietf.org/doc/html/rfc8132#section-6)
    pub const APPLICATION_JSON_PATCH: Self = Self(51);
    /// application/merge-patch+json
    ///
    /// This media type is used to describe a JSON document structure for expressing a set of changes
    /// to be applied to a target JSON document using the JSON Merge Patch algorithm. It is suitable
    /// for use with the HTTP PATCH method and the CoAP PATCH and iPATCH methods.
    ///
    /// JSON Merge Patch is less expressive than JSON Patch but is simpler to use for basic updates.
    ///
    /// Source: [RFC 7396](https://datatracker.ietf.org/doc/html/rfc7396),
    /// [RFC 8132 6](https://datatracker.ietf.org/doc/html/rfc8132#section-6)
    pub const APPLICATION_MERGE_PATCH: Self = Self(52);
    /// application/cbor
    ///
    /// Concise Binary Object Representation.
    ///
    /// Source: [RFC 8949](https://datatracker.ietf.org/doc/html/rfc8949)
    pub const APPLICATION_CBOR: Self = Self(60);
    /// application/cwt
    ///
    /// CBOR Web Token - a compact means of representing claims to be transferred between parties.
    ///
    /// Source: [RFC 8392](https://datatracker.ietf.org/doc/html/rfc8392)
    pub const APPLICATION_CWT: Self = Self(61);
    /// application/multipart-core
    ///
    /// Multipart content format for CoAP.
    ///
    /// Source: [RFC 8710](https://datatracker.ietf.org/doc/html/rfc8710)
    pub const APPLICATION_MULTIPART_CORE: Self = Self(62);
    /// application/cbor-seq
    ///
    /// CBOR Sequence - a concatenation of zero or more CBOR data items.
    ///
    /// Source: [RFC 8742](https://datatracker.ietf.org/doc/html/rfc8742)
    pub const APPLICATION_CBOR_SEQ: Self = Self(63);
    /// application/edhoc+cbor-seq
    ///
    /// Ephemeral Diffie-Hellman Over COSE in CBOR sequence format.
    ///
    /// Source: [RFC 9528](https://datatracker.ietf.org/doc/html/rfc9528)
    pub const APPLICATION_EDHOC_CBOR_SEQ: Self = Self(64);
    /// application/cid-edhoc+cbor-seq
    ///
    /// Connection Identifier EDHOC in CBOR sequence format.
    ///
    /// Source: [RFC 9528](https://datatracker.ietf.org/doc/html/rfc9528)
    pub const APPLICATION_CID_EDHOC_CBOR_SEQ: Self = Self(65);
    /// application/cose; cose-type="cose-encrypt"
    ///
    /// CBOR Object Signing and Encryption (COSE) - Encrypt message type.
    ///
    /// Source: [RFC 9052](https://datatracker.ietf.org/doc/html/rfc9052)
    pub const APPLICATION_COSE_ENCRYPT: Self = Self(96);
    /// application/cose; cose-type="cose-mac"
    ///
    /// CBOR Object Signing and Encryption (COSE) - Mac message type.
    ///
    /// Source: [RFC 9052](https://datatracker.ietf.org/doc/html/rfc9052)
    pub const APPLICATION_COSE_MAC: Self = Self(97);
    /// application/cose; cose-type="cose-sign"
    ///
    /// CBOR Object Signing and Encryption (COSE) - Sign message type.
    ///
    /// Source: [RFC 9052](https://datatracker.ietf.org/doc/html/rfc9052)
    pub const APPLICATION_COSE_SIGN: Self = Self(98);
    /// application/cose-key
    ///
    /// COSE Key representation.
    ///
    /// Source: [RFC 9052](https://datatracker.ietf.org/doc/html/rfc9052)
    pub const APPLICATION_COSE_KEY: Self = Self(101);
    /// application/cose-key-set
    ///
    /// COSE Key Set representation.
    ///
    /// Source: [RFC 9052](https://datatracker.ietf.org/doc/html/rfc9052)
    pub const APPLICATION_COSE_KEY_SET: Self = Self(102);
    /// application/senml+json
    ///
    /// Sensor Measurement Lists (SenML) in JSON format.
    ///
    /// Source: [RFC 8428](https://datatracker.ietf.org/doc/html/rfc8428)
    pub const APPLICATION_SENML_JSON: Self = Self(110);
    /// application/sensml+json
    ///
    /// Sensor Streaming Measurement Lists (SenSML) in JSON format.
    ///
    /// Source: [RFC 8428](https://datatracker.ietf.org/doc/html/rfc8428)
    pub const APPLICATION_SENSML_JSON: Self = Self(111);
    /// application/senml+cbor
    ///
    /// Sensor Measurement Lists (SenML) in CBOR format.
    ///
    /// Source: [RFC 8428](https://datatracker.ietf.org/doc/html/rfc8428)
    pub const APPLICATION_SENML_CBOR: Self = Self(112);
    /// application/sensml+cbor
    ///
    /// Sensor Streaming Measurement Lists (SenSML) in CBOR format.
    ///
    /// Source: [RFC 8428](https://datatracker.ietf.org/doc/html/rfc8428)
    pub const APPLICATION_SENSML_CBOR: Self = Self(113);
    /// application/senml-exi
    ///
    /// Sensor Measurement Lists (SenML) in EXI format.
    ///
    /// Source: [RFC 8428](https://datatracker.ietf.org/doc/html/rfc8428)
    pub const APPLICATION_SENML_EXI: Self = Self(114);
    /// application/sensml-exi
    ///
    /// Sensor Streaming Measurement Lists (SenSML) in EXI format.
    ///
    /// Source: [RFC 8428](https://datatracker.ietf.org/doc/html/rfc8428)
    pub const APPLICATION_SENSML_EXI: Self = Self(115);
    /// application/yang-data+cbor; id=sid
    ///
    /// YANG data with Schema Item iDentifier (SID) in CBOR format.
    ///
    /// Source: [RFC 9254](https://datatracker.ietf.org/doc/html/rfc9254)
    pub const APPLICATION_YANG_DATA_CBOR_SID: Self = Self(140);

    /// A Content-Format without a named constant, such as one for experimental use.
    pub const fn new(id: u16) -> Self {
        Self(id)
    }
}

impl From<u16> for ContentFormat {
    fn from(id: u16) -> Self {
        Self(id)
    }
}

impl From<ContentFormat> for u16 {
    fn from(format: ContentFormat) -> Self {
        format.0
    }
}

impl From<ContentFormat> for u64 {
    fn from(format: ContentFormat) -> Self {
        format.0.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identifier_equals_its_constant_however_it_was_made() {
        assert_eq!(ContentFormat::new(50), ContentFormat::APPLICATION_JSON);
        assert_eq!(ContentFormat::from(50), ContentFormat::APPLICATION_JSON);
        assert_ne!(ContentFormat::new(65000), ContentFormat::APPLICATION_JSON);
    }
}
