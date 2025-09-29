use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Open Canvas Interchange Format (OCIF) document
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcifDocument {
    /// The OCIF schema URI
    pub ocif: String,
    /// List of nodes (visual items)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nodes: Option<Vec<Node>>,
    /// List of relations (logical connections)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relations: Option<Vec<Relation>>,
    /// List of resources (assets)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resources: Option<Vec<Resource>>,
    /// Declared schemas
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schemas: Option<Vec<SchemaEntry>>,
}

/// A visual node on the canvas
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    /// Unique identifier
    pub id: String,
    /// Position as [x, y] or [x, y, z]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<Vec<f64>>,
    /// Size as [width, height] or [width, height, depth]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<Vec<f64>>,
    /// Reference to a resource
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource: Option<String>,
    /// How to fit the resource in the node
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_fit: Option<ResourceFit>,
    /// Extended node data
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Vec<Extension>>,
    /// Rotation in degrees
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    /// ID of a relation this node represents
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relation: Option<String>,
}

/// Resource fitting options
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceFit {
    None,
    ContainX,
    ContainY,
    Contain,
    Cover,
    Fill,
    Tile,
}

/// A relation between nodes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Relation {
    /// Unique identifier
    pub id: String,
    /// Additional data
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Vec<Extension>>,
    /// ID of a visual node representing this relation
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
}

/// A resource (asset)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resource {
    /// Unique identifier
    pub id: String,
    /// Representations of the resource
    pub representations: Vec<Representation>,
}

/// A representation of a resource
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Representation {
    /// Storage location (URI)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// MIME type
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    /// Inline content
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

/// A schema entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaEntry {
    /// URI of the schema
    pub uri: String,
    /// Inline JSON schema
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<serde_json::Value>,
    /// Override storage location
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// Optional short name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// An extension (arbitrary JSON object with a type field)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extension {
    /// Type of the extension
    #[serde(rename = "type")]
    pub type_: String,
    /// Additional properties (flexible)
    #[serde(flatten)]
    pub properties: HashMap<String, serde_json::Value>,
}

/// Built-in rectangle node extension
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RectNode {
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill_color: Option<String>,
}

/// Built-in oval node extension
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OvalNode {
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill_color: Option<String>,
}

/// Built-in arrow node extension
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArrowNode {
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_color: Option<String>,
    pub start: Vec<f64>,
    pub end: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_marker: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_marker: Option<String>,
}

/// Built-in path node extension
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathNode {
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill_color: Option<String>,
    pub path: String,
}

/// Built-in group relation extension
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupRelation {
    #[serde(rename = "type")]
    pub type_: String,
    pub members: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cascade_delete: Option<bool>,
}

/// Built-in edge relation extension
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeRelation {
    #[serde(rename = "type")]
    pub type_: String,
    pub start: String,
    pub end: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub directed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rel: Option<String>,
}

impl OcifDocument {
    /// Parse OCIF from JSON string
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Serialize OCIF to JSON string
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}
