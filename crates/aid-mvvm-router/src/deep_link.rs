use serde::{Deserialize, Serialize};

use crate::error::RouterError;
use crate::route::{Route, RouteParam, SerializedRoute};
use crate::state::NavigationStack;

pub const DEFAULT_MAX_DEEP_LINK_STACK_DEPTH: u32 = 32;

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
    #[error("deep link route hierarchy contains a cycle at path: {path}")]
    CycleDetected { path: String },
    #[error("deep link route hierarchy exceeds max depth {max_depth}")]
    HierarchyTooDeep { max_depth: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenEntry<R> {
    pub screen_id: aid_mvvm_core::ScreenId,
    pub route: R,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedScreenEntry {
    pub screen_id: aid_mvvm_core::ScreenId,
    pub route: SerializedRoute,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconstructedStack<R> {
    pub entries: Vec<ScreenEntry<R>>,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedReconstructedStack {
    pub entries: Vec<SerializedScreenEntry>,
}

impl<R> ReconstructedStack<R> {
    pub fn destination(&self) -> Option<&ScreenEntry<R>> {
        self.entries.last()
    }

    pub fn ancestors_nearest_first(&self) -> Vec<&ScreenEntry<R>> {
        if self.entries.len() <= 1 {
            Vec::new()
        } else {
            self.entries[..self.entries.len() - 1]
                .iter()
                .rev()
                .collect()
        }
    }

    pub fn deep_link_schedules(
        &self,
        destination_effect_ids: &[aid_mvvm_core::EffectId],
    ) -> Vec<(aid_mvvm_core::ScreenId, aid_mvvm_core::EffectSchedule)> {
        let mut schedules = Vec::new();
        if let Some(destination) = self.destination() {
            schedules.push((
                destination.screen_id.clone(),
                aid_mvvm_core::EffectSchedule {
                    screen_id: Some(destination.screen_id.clone()),
                    priority: aid_mvvm_core::EffectPriority::High,
                    prerequisite_effect_ids: Vec::new(),
                },
            ));
        }
        for ancestor in self.ancestors_nearest_first() {
            schedules.push((
                ancestor.screen_id.clone(),
                aid_mvvm_core::EffectSchedule {
                    screen_id: Some(ancestor.screen_id.clone()),
                    priority: aid_mvvm_core::EffectPriority::Background,
                    prerequisite_effect_ids: destination_effect_ids.to_vec(),
                },
            ));
        }
        schedules
    }
}

impl<R: Clone> ReconstructedStack<R> {
    pub fn routes(&self) -> Vec<R> {
        self.entries
            .iter()
            .map(|entry| entry.route.clone())
            .collect()
    }

    pub fn to_navigation_stack(&self) -> Result<NavigationStack<R>, RouterError> {
        NavigationStack::from_routes(self.routes())
    }
}

impl<R: Route> ReconstructedStack<R> {
    pub fn to_serialized(&self) -> SerializedReconstructedStack {
        SerializedReconstructedStack {
            entries: self
                .entries
                .iter()
                .map(|entry| SerializedScreenEntry {
                    screen_id: entry.screen_id.clone(),
                    route: entry.route.to_serialized(),
                })
                .collect(),
        }
    }
}

pub fn assign_screen_ids<R>(
    routes: Vec<R>,
    next_screen_id: &mut u64,
) -> Result<ReconstructedStack<R>, RouterError> {
    if routes.is_empty() {
        return Err(RouterError::EmptyStack);
    }
    let mut entries = Vec::with_capacity(routes.len());
    for route in routes {
        *next_screen_id = next_screen_id.saturating_add(1);
        entries.push(ScreenEntry {
            screen_id: aid_mvvm_core::ScreenId {
                value: format!("screen-{}", *next_screen_id),
            },
            route,
        });
    }
    Ok(ReconstructedStack { entries })
}

pub fn resolve_route_stack_with_limit<R: Route>(
    destination: R,
    max_depth: u32,
) -> Result<NavigationStack<R>, DeepLinkError> {
    if max_depth == 0 {
        return Err(DeepLinkError::HierarchyTooDeep { max_depth });
    }
    let mut visited: Vec<R> = vec![destination];
    loop {
        let current = visited[visited.len() - 1].clone();
        let parent = match current.parent_route() {
            Some(parent) => parent,
            None => break,
        };
        if visited.contains(&parent) {
            return Err(DeepLinkError::CycleDetected {
                path: parent.to_serialized().path,
            });
        }
        if visited.len() as u32 >= max_depth {
            return Err(DeepLinkError::HierarchyTooDeep { max_depth });
        }
        visited.push(parent);
    }
    visited.reverse();
    NavigationStack::from_routes(visited).map_err(|error| DeepLinkError::Malformed {
        link: String::new(),
        message: error.to_string(),
    })
}

pub fn resolve_route_stack<R: Route>(destination: R) -> Result<NavigationStack<R>, DeepLinkError> {
    resolve_route_stack_with_limit(destination, DEFAULT_MAX_DEEP_LINK_STACK_DEPTH)
}

pub fn resolve_deep_link_stack_with_limit<R: Route>(
    link: &str,
    max_depth: u32,
) -> Result<NavigationStack<R>, DeepLinkError> {
    let destination = parse_deep_link::<R>(link)?;
    resolve_route_stack_with_limit(destination, max_depth)
}

pub fn resolve_deep_link_stack<R: Route>(link: &str) -> Result<NavigationStack<R>, DeepLinkError> {
    resolve_deep_link_stack_with_limit(link, DEFAULT_MAX_DEEP_LINK_STACK_DEPTH)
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

/// Parse a deep link into a [`SerializedRoute`].
///
/// The parser accepts any valid scheme and host; applications that
/// restrict schemes or hosts should check those before routing.
pub fn parse_deep_link_to_serialized(link: &str) -> Result<SerializedRoute, DeepLinkError> {
    let malformed = |message: String| DeepLinkError::Malformed {
        link: link.to_string(),
        message,
    };
    if link.is_empty() {
        return Err(malformed("deep link must not be empty".to_string()));
    }
    if link
        .chars()
        .any(|character| character.is_whitespace() || character.is_ascii_control())
    {
        return Err(malformed(
            "deep link must not contain whitespace or control characters".to_string(),
        ));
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
            return Err(malformed(format!("invalid scheme: {scheme}")));
        }
        let (authority, path_rest): (&str, &str) = match remainder.find('/') {
            Some(position) => match (remainder.get(..position), remainder.get(position..)) {
                (Some(authority_part), Some(path_rest_part)) => (authority_part, path_rest_part),
                _ => {
                    return Err(malformed(
                        "malformed deep link authority or path".to_string(),
                    ));
                }
            },
            None => (remainder, ""),
        };
        if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
            if authority.is_empty() {
                return Err(malformed(
                    "http/https deep link requires a non-empty authority".to_string(),
                ));
            }
            if path_rest.is_empty() {
                "/".to_string()
            } else {
                path_rest.to_string()
            }
        } else if authority.is_empty() {
            if path_rest.is_empty() || !path_rest.starts_with('/') {
                return Err(malformed(
                    "custom scheme deep link requires a path starting with '/'".to_string(),
                ));
            }
            path_rest.to_string()
        } else {
            format!("/{authority}{path_rest}")
        }
    } else {
        return Err(malformed(
            "deep link must start with '/' or contain a scheme".to_string(),
        ));
    };
    let path = percent_decode(&raw_path, false).map_err(malformed)?;
    if path.is_empty() || !path.starts_with('/') {
        return Err(malformed("decoded path must start with '/'".to_string()));
    }
    if path.starts_with("//") {
        return Err(malformed(
            "deep link path must not start with '//'".to_string(),
        ));
    }
    if path.chars().any(char::is_control) {
        return Err(malformed(
            "decoded path must not contain control characters".to_string(),
        ));
    }
    let mut params: Vec<RouteParam> = Vec::new();
    if let Some(query_string) = query
        && !query_string.is_empty()
    {
        for segment in query_string.split('&') {
            if segment.is_empty() {
                return Err(malformed("empty query segment".to_string()));
            }
            let (raw_key, raw_value) = match segment.split_once('=') {
                Some((key_part, value_part)) => (key_part, value_part),
                None => (segment, ""),
            };
            let key = percent_decode(raw_key, true).map_err(malformed)?;
            let value = percent_decode(raw_value, true).map_err(malformed)?;
            if key.trim().is_empty() {
                return Err(malformed("query key must not be empty".to_string()));
            }
            let param =
                RouteParam::new(key, value).map_err(|error| malformed(error.to_string()))?;
            params.push(param);
        }
    }
    SerializedRoute::new(path, params).map_err(|error| malformed(error.to_string()))
}

/// Parse a deep link into a typed route.
///
/// The parser accepts any valid scheme and host; applications that
/// restrict schemes or hosts should check those before routing.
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
