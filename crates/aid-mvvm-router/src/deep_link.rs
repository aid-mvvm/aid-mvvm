use serde::{Deserialize, Serialize};

use crate::error::RouterError;
use crate::route::{Route, RouteParam, SerializedRoute};

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Error)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeepLinkError {
    #[error("malformed deep link '{link}': {message}")]
    Malformed { link: String, message: String },
    #[error("unknown deep link path: {path}")]
    Unknown { path: String },
}

pub(crate) fn percent_decode(input: &str, plus_as_space: bool) -> Result<String, String> {
    fn hex_value(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    let bytes = input.as_bytes();
    let mut decoded: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes.get(index) {
            Some(&byte) => {
                if byte == b'+' && plus_as_space {
                    decoded.push(b' ');
                    index += 1;
                } else if byte == b'%' {
                    let high_byte = match bytes.get(index + 1) {
                        Some(&value) => value,
                        None => {
                            return Err("truncated percent encoding".to_string());
                        }
                    };
                    let low_byte = match bytes.get(index + 2) {
                        Some(&value) => value,
                        None => {
                            return Err("truncated percent encoding".to_string());
                        }
                    };
                    let high = match hex_value(high_byte) {
                        Some(value) => value,
                        None => {
                            return Err(format!(
                                "invalid percent encoding: %{high_byte:02X}{low_byte:02X}"
                            ));
                        }
                    };
                    let low = match hex_value(low_byte) {
                        Some(value) => value,
                        None => {
                            return Err(format!(
                                "invalid percent encoding: %{high_byte:02X}{low_byte:02X}"
                            ));
                        }
                    };
                    decoded.push((high << 4) | low);
                    index += 3;
                } else {
                    decoded.push(byte);
                    index += 1;
                }
            }
            None => {
                return Err(format!("unexpected end of input at byte {index}"));
            }
        }
    }
    String::from_utf8(decoded).map_err(|error| error.to_string())
}

pub fn parse_deep_link_to_serialized(link: &str) -> Result<SerializedRoute, DeepLinkError> {
    if link.is_empty() {
        return Err(DeepLinkError::Malformed {
            link: link.to_string(),
            message: "deep link must not be empty".to_string(),
        });
    }
    if link
        .chars()
        .any(|character| character.is_whitespace() || character.is_ascii_control())
    {
        return Err(DeepLinkError::Malformed {
            link: link.to_string(),
            message: "deep link must not contain whitespace or control characters".to_string(),
        });
    }
    let without_fragment = match link.split_once('#') {
        Some((before, _)) => before,
        None => link,
    };
    let (base, query) = match without_fragment.split_once('?') {
        Some((base_part, query_part)) => (base_part, Some(query_part)),
        None => (without_fragment, None),
    };
    let raw_path = if base.starts_with('/') {
        base.to_string()
    } else if let Some((scheme, remainder)) = base.split_once("://") {
        let mut scheme_chars = scheme.chars();
        let valid_scheme = match scheme_chars.next() {
            Some(first) => {
                first.is_ascii_alphabetic()
                    && scheme_chars.all(|character| {
                        character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
                    })
            }
            None => false,
        };
        if !valid_scheme {
            return Err(DeepLinkError::Malformed {
                link: link.to_string(),
                message: format!("invalid scheme: {scheme}"),
            });
        }
        let (authority, path_rest): (&str, &str) = match remainder.find('/') {
            Some(position) => match (remainder.get(..position), remainder.get(position..)) {
                (Some(authority_part), Some(path_rest_part)) => (authority_part, path_rest_part),
                _ => {
                    return Err(DeepLinkError::Malformed {
                        link: link.to_string(),
                        message: "malformed deep link authority or path".to_string(),
                    });
                }
            },
            None => (remainder, ""),
        };
        if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
            if authority.is_empty() {
                return Err(DeepLinkError::Malformed {
                    link: link.to_string(),
                    message: "http/https deep link requires a non-empty authority".to_string(),
                });
            }
            if path_rest.is_empty() {
                "/".to_string()
            } else {
                path_rest.to_string()
            }
        } else if authority.is_empty() {
            if path_rest.is_empty() || !path_rest.starts_with('/') {
                return Err(DeepLinkError::Malformed {
                    link: link.to_string(),
                    message: "custom scheme deep link requires a path starting with '/'"
                        .to_string(),
                });
            }
            path_rest.to_string()
        } else {
            format!("/{authority}{path_rest}")
        }
    } else {
        return Err(DeepLinkError::Malformed {
            link: link.to_string(),
            message: "deep link must start with '/' or contain a scheme".to_string(),
        });
    };
    let path = match percent_decode(&raw_path, false) {
        Ok(decoded) => decoded,
        Err(message) => {
            return Err(DeepLinkError::Malformed {
                link: link.to_string(),
                message,
            });
        }
    };
    if path.is_empty() || !path.starts_with('/') {
        return Err(DeepLinkError::Malformed {
            link: link.to_string(),
            message: "decoded path must start with '/'".to_string(),
        });
    }
    let mut params: Vec<RouteParam> = Vec::new();
    if let Some(query_string) = query
        && !query_string.is_empty()
    {
        for segment in query_string.split('&') {
            if segment.is_empty() {
                return Err(DeepLinkError::Malformed {
                    link: link.to_string(),
                    message: "empty query segment".to_string(),
                });
            }
            let (raw_key, raw_value) = match segment.split_once('=') {
                Some((key_part, value_part)) => (key_part, value_part),
                None => (segment, ""),
            };
            let key = match percent_decode(raw_key, true) {
                Ok(decoded) => decoded,
                Err(message) => {
                    return Err(DeepLinkError::Malformed {
                        link: link.to_string(),
                        message,
                    });
                }
            };
            let value = match percent_decode(raw_value, true) {
                Ok(decoded) => decoded,
                Err(message) => {
                    return Err(DeepLinkError::Malformed {
                        link: link.to_string(),
                        message,
                    });
                }
            };
            if key.trim().is_empty() {
                return Err(DeepLinkError::Malformed {
                    link: link.to_string(),
                    message: "query key must not be empty".to_string(),
                });
            }
            let param = match RouteParam::new(key, value) {
                Ok(param) => param,
                Err(error) => {
                    return Err(DeepLinkError::Malformed {
                        link: link.to_string(),
                        message: error.to_string(),
                    });
                }
            };
            params.push(param);
        }
    }
    match SerializedRoute::new(path, params) {
        Ok(route) => Ok(route),
        Err(error) => Err(DeepLinkError::Malformed {
            link: link.to_string(),
            message: error.to_string(),
        }),
    }
}

pub fn parse_deep_link<R: Route>(link: &str) -> Result<R, DeepLinkError> {
    let serialized = parse_deep_link_to_serialized(link)?;
    match R::from_serialized(&serialized) {
        Ok(route) => Ok(route),
        Err(RouterError::UnknownRoute { path }) => Err(DeepLinkError::Unknown { path }),
        Err(other) => Err(DeepLinkError::Malformed {
            link: link.to_string(),
            message: other.to_string(),
        }),
    }
}
