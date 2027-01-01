use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::error::RouterError;
use crate::transition::{NavigationTransition, NavigationTransitionKind};

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteParam {
    pub key: String,
    pub value: String,
}

impl RouteParam {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Result<Self, RouterError> {
        let key = key.into();
        if key.trim().is_empty() {
            return Err(RouterError::EmptyRouteParamKey);
        }
        Ok(Self {
            key,
            value: value.into(),
        })
    }

    pub fn validate(&self) -> Result<(), RouterError> {
        if self.key.trim().is_empty() {
            return Err(RouterError::EmptyRouteParamKey);
        }
        Ok(())
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedRoute {
    pub path: String,
    pub params: Vec<RouteParam>,
}

impl SerializedRoute {
    pub fn new(path: impl Into<String>, params: Vec<RouteParam>) -> Result<Self, RouterError> {
        let route = Self {
            path: path.into(),
            params,
        };
        route.validate()?;
        Ok(route)
    }

    pub fn from_path(path: impl Into<String>) -> Result<Self, RouterError> {
        Self::new(path, Vec::new())
    }

    pub fn with_param(
        mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<Self, RouterError> {
        let param = RouteParam::new(key, value)?;
        self.params.push(param);
        self.validate()?;
        Ok(self)
    }

    pub fn param(&self, key: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|param| param.key == key)
            .map(|param| param.value.as_str())
    }

    pub fn validate(&self) -> Result<(), RouterError> {
        if self.path.is_empty() || !self.path.starts_with('/') {
            return Err(RouterError::InvalidRoutePath {
                path: self.path.clone(),
            });
        }
        for param in &self.params {
            if param.key.trim().is_empty() {
                return Err(RouterError::EmptyRouteParamKey);
            }
        }
        Ok(())
    }
}

pub trait Route: Clone + PartialEq + Eq + Serialize + DeserializeOwned {
    fn default_transition(&self, _kind: NavigationTransitionKind) -> Option<NavigationTransition> {
        None
    }

    fn parent_route(&self) -> Option<Self> {
        None
    }

    fn to_serialized(&self) -> SerializedRoute;
    /// Deserialize a route from its serialized form.
    ///
    /// Implementations should return `RouterError::UnknownRoute` for
    /// unrecognized paths and `RouterError::RouteDeserializationFailed`
    /// for bad parameters.
    fn from_serialized(serialized: &SerializedRoute) -> Result<Self, RouterError>;
}

impl Route for SerializedRoute {
    fn to_serialized(&self) -> SerializedRoute {
        self.clone()
    }

    fn from_serialized(serialized: &SerializedRoute) -> Result<Self, RouterError> {
        serialized.validate()?;
        Ok(serialized.clone())
    }
}
