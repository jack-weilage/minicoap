/// CoAP option number.
///
/// Options are used in CoAP messages to express additional information. Each option instance in a
/// message specifies the Option Number of the defined CoAP option, the length of the Option Value,
/// and the Option Value itself.
///
/// Use a named constant such as [`OptionNumber::URI_PATH`], or [`OptionNumber::new`] for a number
/// without one. Endpoints can ignore elective options they don't understand, but a message with an
/// unknown [critical](Self::is_critical) option must be rejected.
///
/// Source: [RFC 7252 5.10](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(transparent)]
pub struct OptionNumber(u16);

impl OptionNumber {
    /// The If-Match Option MAY be used to make a request conditional on the current existence or
    /// value of an ETag for one or more representations of the target resource. If-Match is
    /// generally useful for resource update requests, such as PUT requests, as a means for
    /// protecting against accidental overwrites when multiple clients are acting in parallel on
    /// the same resource (i.e., the "lost update" problem).
    ///
    /// The value of an If-Match option is either an ETag or the empty string. An If-Match option
    /// with an ETag matches a representation with that exact ETag. An If-Match option with an
    /// empty value matches any existing representation (i.e., it places the precondition on the
    /// existence of any current representation for the target resource).
    ///
    /// The If-Match Option can occur multiple times. If any of the options match, then the
    /// condition is fulfilled.
    ///
    /// If there is one or more If-Match Options, but none of the options match, then the condition
    /// is not fulfilled.
    ///
    /// Source: [RFC 7252 5.10.8.1](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.8.1)
    pub const IF_MATCH: Self = Self(1);
    /// The Uri-Host Option specifies the Internet host of the resource being requested.
    ///
    /// The default value of the Uri-Host Option is the IP literal representing the destination IP
    /// address of the request message. The default value for the Uri-Host Option is sufficient
    /// for requests to most servers. Explicit Uri-Host Options are typically used when an
    /// endpoint hosts multiple virtual servers.
    ///
    /// The Uri-Path Option can contain any character sequence. No percent-encoding is performed.
    /// The value of a Uri-Path Option MUST NOT be "." or ".." (as the request URI must be resolved
    /// before parsing it into options).
    ///
    /// Source: [RFC 7252 5.10.1](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.1)
    pub const URI_HOST: Self = Self(3);
    /// The ETag Option in a response provides the current value (i.e., after the request was
    /// processed) of the entity-tag for the "tagged representation". If no Location-* options are
    /// present, the tagged representation is the selected representation of the target resource. If
    /// one or more Location-* options are present and thus a location URI is indicated, the tagged
    /// representation is the representation that would be retrieved by a GET request to the location
    /// URI.
    ///
    /// An ETag response option can be included with any response for which there is a tagged
    /// representation. The ETag Option MUST NOT occur more than once in a response.
    ///
    /// In a GET request, an endpoint that has one or more representations previously obtained from
    /// the resource, and has obtained ETag response options with these, can specify an instance of
    /// the ETag Option for one or more of these stored responses. A server can issue a 2.03 Valid
    /// response in place of a 2.05 Content response if one of the ETags given is the entity-tag for
    /// the current representation. The ETag Option MAY occur zero, one, or multiple times in a
    /// request.
    ///
    /// Source: [RFC 7252 5.10.6](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.6)
    pub const ETAG: Self = Self(4);
    /// The If-None-Match Option MAY be used to make a request conditional on the nonexistence of
    /// the target resource. If-None-Match is useful for resource creation requests, such as PUT
    /// requests, as a means for protecting against accidental overwrites when multiple clients are
    /// acting in parallel on the same resource. The If-None-Match Option carries no value.
    ///
    /// If the target resource does exist, then the condition is not fulfilled.
    ///
    /// (It is not very useful to combine If-Match and If-None-Match options in one request,
    /// because the condition will then never be fulfilled.)
    ///
    /// Source: [RFC 7252 5.10.8.2](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.8.2)
    pub const IF_NONE_MATCH: Self = Self(5);
    /// The Observe Option lets a client follow a resource over time. In a GET or FETCH request, the
    /// value 0 registers the client as an observer and 1 deregisters it. In a response, it marks
    /// the message as a notification, and the value is a sequence number for detecting reordering.
    ///
    /// The option value is a uint with 0-3 bytes. This is an elective option that is unsafe to
    /// forward and not repeatable.
    ///
    /// Source: [RFC 7641 2](https://datatracker.ietf.org/doc/html/rfc7641#section-2)
    pub const OBSERVE: Self = Self(6);
    /// The Uri-Port Option specifies the transport-layer port number of the resource.
    ///
    /// The default value of the Uri-Port Option is the destination UDP port. The default value for
    /// the Uri-Port Option is sufficient for requests to most servers. Explicit Uri-Port Options
    /// are typically used when an endpoint hosts multiple virtual servers.
    ///
    /// Source: [RFC 7252 5.10.1](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.1)
    pub const URI_PORT: Self = Self(7);
    /// The Location-Path and Location-Query Options together indicate a relative URI that consists
    /// either of an absolute path, a query string, or both. A combination of these options is
    /// included in a 2.01 (Created) response to indicate the location of the resource created as the
    /// result of a POST request.
    ///
    /// Each Location-Path Option specifies one segment of the absolute path to the resource. The
    /// Location-Path Option can contain any character sequence. No percent-encoding is performed.
    /// The value of a Location-Path Option MUST NOT be "." or "..".
    ///
    /// If a response with one or more Location-Path and/or Location-Query Options passes through a
    /// cache that interprets these options and the implied URI identifies one or more currently
    /// stored responses, those entries MUST be marked as not fresh.
    ///
    /// Source: [RFC 7252 5.10.7](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.7)
    pub const LOCATION_PATH: Self = Self(8);
    /// The OSCORE Option indicates that the message is protected with Object Security for
    /// Constrained RESTful Environments (OSCORE). The value holds the compressed COSE object
    /// parameters needed to verify and decrypt the message.
    ///
    /// This is a critical option that is safe to forward, part of the cache key, and not
    /// repeatable.
    ///
    /// Source: [RFC 8613 2](https://datatracker.ietf.org/doc/html/rfc8613#section-2)
    pub const OSCORE: Self = Self(9);
    /// The Uri-Host, Uri-Port, Uri-Path, and Uri-Query Options are used to specify the target
    /// resource of a request to a CoAP origin server. Each Uri-Path Option specifies one segment of
    /// the absolute path to the resource.
    ///
    /// The Uri-Path Option can contain any character sequence. No percent-encoding is performed. The
    /// value of a Uri-Path Option MUST NOT be "." or ".." (as the request URI must be resolved
    /// before parsing it into options).
    ///
    /// Source: [RFC 7252 5.10.1](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.1)
    pub const URI_PATH: Self = Self(11);
    /// The Content-Format Option indicates the representation format of the message payload. The
    /// representation format is given as a numeric Content-Format identifier that is defined in the
    /// "CoAP Content-Formats" registry. In the absence of the option, no default value is assumed,
    /// i.e., the representation format of any representation message payload is indeterminate.
    ///
    /// Source: [RFC 7252 5.10.3](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.3)
    pub const CONTENT_FORMAT: Self = Self(12);
    /// The Max-Age Option indicates the maximum time a response may be cached before it is
    /// considered not fresh (see Section 5.6.1).
    ///
    /// The option value is an integer number of seconds between 0 and 2**32-1 inclusive (about
    /// 136.1 years). A default value of 60 seconds is assumed in the absence of the option in a
    /// response.
    ///
    /// The value is intended to be current at the time of transmission. Servers that provide
    /// resources with strict tolerances on the value of Max-Age SHOULD update the value before
    /// each retransmission. (See also Section 5.7.1.)
    ///
    /// Source: [RFC 7252 5.10.5](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.5)
    pub const MAX_AGE: Self = Self(14);
    /// The Uri-Host, Uri-Port, Uri-Path, and Uri-Query Options are used to specify the target
    /// resource of a request to a CoAP origin server. Each Uri-Query Option specifies one argument
    /// parameterizing the resource.
    ///
    /// The Uri-Query Option can contain any character sequence. No percent-encoding is performed.
    ///
    /// Source: [RFC 7252 5.10.1](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.1)
    pub const URI_QUERY: Self = Self(15);
    /// The Hop-Limit Option is used to detect and prevent infinite loops between proxies. Each
    /// proxy decrements the value, and answers with 5.08 (Hop Limit Reached) when it reaches 0.
    ///
    /// The option value is a uint between 1 and 255. This is an elective option that is safe to
    /// forward and not repeatable.
    ///
    /// Source: [RFC 8768 3](https://datatracker.ietf.org/doc/html/rfc8768#section-3)
    pub const HOP_LIMIT: Self = Self(16);
    /// The CoAP Accept option can be used to indicate which Content-Format is acceptable to the
    /// client. The representation format is given as a numeric Content-Format identifier that is
    /// defined in the "CoAP Content-Formats" registry (Section 12.3). If no Accept option is given,
    /// the client does not express a preference (thus no default value is assumed). The client
    /// prefers the representation returned by the server to be in the Content-Format indicated.
    /// The server returns the preferred Content-Format if available. If the preferred Content-
    /// Format cannot be returned, then a 4.06 "Not Acceptable" MUST be sent as a response, unless
    /// another error code takes precedence for this response.
    ///
    /// Source: [RFC 7252 5.10.4](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.4)
    pub const ACCEPT: Self = Self(17);
    /// The Q-Block1 Option provides block-wise transfer of request payloads over networks with
    /// heavy packet loss, without waiting for a response to each block. The value has the same
    /// structure as that of [`BLOCK1`](Self::BLOCK1).
    ///
    /// This is a critical option.
    ///
    /// Source: [RFC 9177 4.1](https://datatracker.ietf.org/doc/html/rfc9177#section-4.1)
    pub const Q_BLOCK1: Self = Self(19);
    /// The Location-Path and Location-Query Options together indicate a relative URI that consists
    /// either of an absolute path, a query string, or both. A combination of these options is
    /// included in a 2.01 (Created) response to indicate the location of the resource created as the
    /// result of a POST request.
    ///
    /// Each Location-Query Option specifies one argument parameterizing the resource. The
    /// Location-Query Option can contain any character sequence. No percent-encoding is performed.
    ///
    /// If a response with one or more Location-Path and/or Location-Query Options passes through a
    /// cache that interprets these options and the implied URI identifies one or more currently
    /// stored responses, those entries MUST be marked as not fresh.
    ///
    /// Source: [RFC 7252 5.10.7](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.7)
    pub const LOCATION_QUERY: Self = Self(20);
    /// The EDHOC Option indicates that the request payload combines an EDHOC message_3 with
    /// OSCORE-protected data. The option carries no value.
    ///
    /// This is a critical option.
    ///
    /// Source: [RFC 9668 3.1](https://datatracker.ietf.org/doc/html/rfc9668#section-3.1)
    pub const EDHOC: Self = Self(21);
    /// The Block2 Option provides block-wise transfer of response payloads. It indicates a
    /// block-wise transfer and describes how this specific block-wise payload forms part of the
    /// entire body being transferred. The option value is a variable-size (0 to 3 byte) unsigned
    /// integer encoding the block number (NUM), more flag (M), and size exponent (SZX).
    ///
    /// This is a Critical option.
    ///
    /// Source: [RFC 7959 2.1](https://datatracker.ietf.org/doc/html/rfc7959#section-2.1)
    pub const BLOCK2: Self = Self(23);
    /// The Block1 Option provides block-wise transfer of request payloads. It indicates a
    /// block-wise transfer and describes how this specific block-wise payload forms part of the
    /// entire body being transferred. The option value is a variable-size (0 to 3 byte) unsigned
    /// integer encoding the block number (NUM), more flag (M), and size exponent (SZX).
    ///
    /// This is a Critical option.
    ///
    /// Source: [RFC 7959 2.1](https://datatracker.ietf.org/doc/html/rfc7959#section-2.1)
    pub const BLOCK1: Self = Self(27);
    /// The Size2 Option indicates the size of the resource representation transferred in
    /// responses. In a request with value 0, it asks the server to provide a size estimate. In a
    /// response carrying a Block2 Option, it indicates the current estimate the server has of the
    /// total size of the resource representation, measured in bytes.
    ///
    /// This is an Elective option.
    ///
    /// Source: [RFC 7959 4](https://datatracker.ietf.org/doc/html/rfc7959#section-4)
    pub const SIZE2: Self = Self(28);
    /// The Q-Block2 Option provides block-wise transfer of response payloads over networks with
    /// heavy packet loss, without requesting each block separately. The value has the same
    /// structure as that of [`BLOCK2`](Self::BLOCK2).
    ///
    /// This is a critical option.
    ///
    /// Source: [RFC 9177 4.1](https://datatracker.ietf.org/doc/html/rfc9177#section-4.1)
    pub const Q_BLOCK2: Self = Self(31);
    /// The Proxy-Uri Option is used to make a request to a forward-proxy. The forward-proxy is
    /// requested to forward the request or service it from a valid cache and return the response.
    ///
    /// The option value is an absolute-URI. Note that the forward-proxy MAY forward the request on
    /// to another proxy or directly to the server specified by the absolute-URI. In order to avoid
    /// request loops, a proxy MUST be able to recognize all of its server names, including any
    /// aliases, local variations, and the numeric IP addresses.
    ///
    /// An endpoint receiving a request with a Proxy-Uri Option that is unable or unwilling to act as
    /// a forward-proxy for the request MUST cause the return of a 5.05 (Proxying Not Supported)
    /// response.
    ///
    /// The Proxy-Uri Option MUST take precedence over any of the Uri-Host, Uri-Port, Uri-Path or
    /// Uri-Query options (each of which MUST NOT be included in a request containing the Proxy-Uri
    /// Option).
    ///
    /// Source: [RFC 7252 5.10.2](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.2)
    pub const PROXY_URI: Self = Self(35);
    /// As a special case to simplify many proxy clients, the absolute-URI can be constructed from
    /// the Uri-* options. When a Proxy-Scheme Option is present, the absolute-URI is constructed as
    /// follows: a CoAP URI is constructed from the Uri-* options as defined in Section 6.5. In the
    /// resulting URI, the initial scheme up to, but not including, the following colon is then
    /// replaced by the content of the Proxy-Scheme Option.
    ///
    /// Note that this case is only applicable if the components of the desired URI other than the
    /// scheme component actually can be expressed using Uri-* options; for example, to represent a
    /// URI with a userinfo component in the authority, only Proxy-Uri can be used.
    ///
    /// Source: [RFC 7252 5.10.2](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.2)
    pub const PROXY_SCHEME: Self = Self(39);
    /// The Size1 Option indicates the size of the resource representation in a request. In a
    /// request carrying a Block1 Option, it indicates the current estimate the client has of the
    /// total size of the resource representation, measured in bytes. In a 4.13 response, it
    /// indicates the maximum size of request entity that the server is able and willing to handle.
    ///
    /// This is an Elective option.
    ///
    /// Source: [RFC 7252 5.10.9](https://datatracker.ietf.org/doc/html/rfc7252#section-5.10.9),
    /// [RFC 7959 4](https://datatracker.ietf.org/doc/html/rfc7959#section-4)
    pub const SIZE1: Self = Self(60);
    /// The Echo Option enables a CoAP server to verify the freshness of a request or to force a
    /// client to demonstrate reachability at its claimed network address. The Echo option value is
    /// a challenge from the server to the client, included in a response and echoed back to the
    /// server in subsequent requests.
    ///
    /// The option value is opaque and should be treated as such by clients. Typical length is
    /// 1-40 bytes. This is an elective option that is safe to forward and not part of the cache key.
    ///
    /// Source: [RFC 9175 2.2](https://datatracker.ietf.org/doc/html/rfc9175#section-2.2)
    pub const ECHO: Self = Self(252);
    /// The No-Response Option enables clients to explicitly express their disinterest in receiving
    /// responses from the server. This option uses a bitmap to indicate disinterest in all or
    /// specific classes of responses: 0 (empty, interested in all), 2 (suppress 2.xx success),
    /// 8 (suppress 4.xx client errors), 16 (suppress 5.xx server errors). Values can be combined
    /// using bitwise OR (e.g., 26 suppresses all response classes).
    ///
    /// The option value is a uint with 0-1 bytes. This is an elective option that is unsafe to
    /// forward, part of the cache key, and not repeatable.
    ///
    /// Source: [RFC 7967](https://datatracker.ietf.org/doc/html/rfc7967)
    pub const NO_RESPONSE: Self = Self(258);
    /// The Request-Tag Option allows a CoAP server to match block-wise message fragments belonging
    /// to the same request. It provides a short-lived identifier set by the client to distinguish
    /// concurrent block-wise request operations on a single resource.
    ///
    /// The option value is opaque with a length of 0-8 bytes. This is an elective option that is
    /// safe to forward, part of the cache key, and repeatable.
    ///
    /// Source: [RFC 9175 3.2](https://datatracker.ietf.org/doc/html/rfc9175#section-3.2)
    pub const REQUEST_TAG: Self = Self(292);

    /// An option number without a named constant, such as one for private use.
    pub const fn new(number: u16) -> Self {
        Self(number)
    }

    /// Checks if the option number is critical.
    pub const fn is_critical(self) -> bool {
        self.0 & 1 == 1
    }

    /// Checks if the option number is unsafe.
    pub const fn is_unsafe(self) -> bool {
        self.0 & 2 == 2
    }

    /// Checks if the option number is no-cache-key.
    pub const fn is_no_cache_key(self) -> bool {
        self.0 & 0x1e == 0x1c
    }
}

impl From<u16> for OptionNumber {
    fn from(number: u16) -> Self {
        Self(number)
    }
}

impl From<OptionNumber> for u16 {
    fn from(number: OptionNumber) -> Self {
        number.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_equals_its_constant_however_it_was_made() {
        const PRIVATE: OptionNumber = OptionNumber::new(65000);

        assert_eq!(OptionNumber::new(11), OptionNumber::URI_PATH);
        assert_eq!(OptionNumber::from(11), OptionNumber::URI_PATH);
        assert!(matches!(OptionNumber::from(65000), PRIVATE));
    }

    #[test]
    fn properties_follow_from_the_number() {
        // The Critical, Unsafe and NoCacheKey columns of the options' specifications.
        assert!(!OptionNumber::OBSERVE.is_critical());
        assert!(OptionNumber::OBSERVE.is_unsafe());
        assert!(OptionNumber::OSCORE.is_critical());
        assert!(!OptionNumber::OSCORE.is_unsafe());
        assert!(OptionNumber::SIZE1.is_no_cache_key());
        assert!(!OptionNumber::HOP_LIMIT.is_no_cache_key());
    }
}
