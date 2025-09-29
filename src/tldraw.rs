use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Tldraw file format
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TldrawFile {
    /// File format version
    #[serde(rename = "tldrawFileFormatVersion")]
    pub tldraw_file_format_version: Option<u32>,
    /// Schema information
    pub schema: Option<SerializedSchema>,
    /// Records array (can be named differently)
    #[serde(alias = "records", alias = "store")]
    pub records: Option<Vec<TLRecord>>,
}

/// Serialized schema
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializedSchema {
    /// Schema version (can be named differently)
    #[serde(alias = "schemaVersion", alias = "schema_version")]
    pub schema_version: Option<u32>,
    /// Store version
    #[serde(alias = "storeVersion", alias = "store_version")]
    pub store_version: Option<u32>,
    /// Record versions by type
    #[serde(alias = "recordVersions", alias = "record_versions")]
    pub record_versions: Option<HashMap<String, u32>>,
}

/// Legacy snapshot format (for backward compatibility)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TldrawSnapshot {
    /// Schema information
    pub schema: Option<SerializedSchema>,
    /// Store of records (can be named differently)
    #[serde(alias = "store", alias = "records")]
    pub store: Option<HashMap<String, TLRecord>>,
}

/// Flexible Tldraw data format (handles multiple formats)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TldrawData {
    /// Full file format with metadata
    File(TldrawFile),
    /// Just records array
    Records(Vec<TLRecord>),
    /// Legacy snapshot format
    Snapshot(TldrawSnapshot),
    /// Generic JSON object (fallback for unknown formats)
    Generic(serde_json::Value),
}

/// Base record structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TLRecord {
    /// Record ID
    pub id: String,
    /// Record type name
    #[serde(rename = "typeName")]
    pub type_name: Option<String>,
    /// Specific type (can be used as typeName if typeName is missing)
    #[serde(rename = "type")]
    pub type_: Option<String>,
    /// Additional properties (flattened)
    #[serde(flatten)]
    pub properties: HashMap<String, serde_json::Value>,
}

impl TLRecord {
    /// Get the effective type name for this record
    pub fn effective_type_name(&self) -> String {
        if let Some(ref type_name) = self.type_name {
            return type_name.clone();
        }

        // Try to derive from id prefix (e.g., "shape:id" -> "shape")
        if let Some(colon_pos) = self.id.find(':') {
            self.id[..colon_pos].to_string()
        } else {
            // Fallback to type_ if available
            self.type_
                .as_ref()
                .unwrap_or(&"unknown".to_string())
                .clone()
        }
    }
}

/// Shape record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TLShape {
    pub id: String,
    #[serde(rename = "typeName")]
    pub type_name: String,
    #[serde(rename = "type")]
    pub type_: String,
    pub parent_id: String,
    pub x: f64,
    pub y: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    pub index: String,
    pub opacity: f64,
    pub is_locked: bool,
    pub props: serde_json::Value,
    pub meta: serde_json::Value,
}

/// Asset record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TLAsset {
    pub id: String,
    #[serde(rename = "typeName")]
    pub type_name: String,
    #[serde(rename = "type")]
    pub type_: String,
    pub props: serde_json::Value,
    pub meta: serde_json::Value,
}

/// Page record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TLPage {
    pub id: String,
    #[serde(rename = "typeName")]
    pub type_name: String,
    pub name: String,
    pub index: String,
    pub meta: serde_json::Value,
}

/// Instance record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TLInstance {
    pub id: String,
    #[serde(rename = "typeName")]
    pub type_name: String,
    pub current_page_id: String,
    pub following_user_id: Option<String>,
    pub opacity_for_next_shape: f64,
    pub styles_for_next_shape: serde_json::Value,
    pub brush: Option<serde_json::Value>,
    pub pointed_shape_id: Option<String>,
    pub hovered_shape_id: Option<String>,
    pub selected_shape_ids: Vec<String>,
    pub erasing_shape_ids: Vec<String>,
    pub hinting_shape_ids: Vec<String>,
    pub focused_group_id: Option<String>,
    pub editing_shape_id: Option<String>,
    pub cropping_shape_id: Option<String>,
    pub meta: serde_json::Value,
}

/// Instance page state record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TLInstancePageState {
    pub id: String,
    #[serde(rename = "typeName")]
    pub type_name: String,
    pub page_id: String,
    pub camera: TLCamera,
    pub selected_shape_ids: Vec<String>,
    pub hovered_shape_id: Option<String>,
    pub erasing_shape_ids: Vec<String>,
    pub hinting_shape_ids: Vec<String>,
    pub focused_group_id: Option<String>,
    pub meta: serde_json::Value,
}

/// Camera state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TLCamera {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Binding record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TLBinding {
    pub id: String,
    #[serde(rename = "typeName")]
    pub type_name: String,
    #[serde(rename = "type")]
    pub type_: String,
    pub from_id: String,
    pub to_id: String,
    pub props: serde_json::Value,
    pub meta: serde_json::Value,
}

/// Pointer record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TLPointer {
    pub id: String,
    #[serde(rename = "typeName")]
    pub type_name: String,
    pub x: f64,
    pub y: f64,
    pub last_activity_timestamp: u64,
    pub meta: serde_json::Value,
}

impl TldrawFile {
    /// Parse Tldraw file from JSON string
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Convert to legacy snapshot format for compatibility
    pub fn to_snapshot(self) -> TldrawSnapshot {
        let mut store = HashMap::new();
        if let Some(records) = self.records {
            for record in records {
                let key = format!("{}:{}", record.effective_type_name(), record.id);
                store.insert(key, record);
            }
        }
        TldrawSnapshot {
            schema: self.schema,
            store: Some(store),
        }
    }

    /// Get all shapes from the file
    pub fn shapes(&self) -> Vec<TLRecord> {
        self.records
            .as_ref()
            .unwrap_or(&vec![])
            .iter()
            .filter(|record| record.effective_type_name() == "shape")
            .cloned()
            .collect()
    }

    /// Get all assets from the file
    pub fn assets(&self) -> Vec<TLRecord> {
        self.records
            .as_ref()
            .unwrap_or(&vec![])
            .iter()
            .filter(|record| record.effective_type_name() == "asset")
            .cloned()
            .collect()
    }

    /// Get all pages from the file
    pub fn pages(&self) -> Vec<TLRecord> {
        self.records
            .as_ref()
            .unwrap_or(&vec![])
            .iter()
            .filter(|record| record.effective_type_name() == "page")
            .cloned()
            .collect()
    }
}

impl TldrawSnapshot {
    /// Parse Tldraw snapshot from JSON string (legacy format)
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Validate that records look like actual Tldraw records
    fn validate_tldraw_records(records: &[TLRecord]) -> bool {
        if records.is_empty() {
            return false;
        }

        // Check that at least some records have the expected Tldraw structure
        let valid_count = records
            .iter()
            .filter(|record| {
                let effective_type = record.effective_type_name();
                !record.id.is_empty()
                    && !effective_type.is_empty()
                    && matches!(
                        effective_type.as_str(),
                        "shape"
                            | "page"
                            | "document"
                            | "asset"
                            | "instance"
                            | "instance_page_state"
                            | "binding"
                            | "pointer"
                            | "user"
                            | "user_presence"
                    )
            })
            .count();

        // Require at least 50% of records to be valid Tldraw records
        valid_count >= records.len() / 2
    }

    /// Extract records from generic JSON structure
    fn extract_records_from_generic(
        value: serde_json::Value,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        // Try different strategies to extract records from the JSON

        // Strategy 1: Look for a "records" array
        if let Some(records) = value.get("records") {
            if let Some(records_array) = records.as_array() {
                let records: Result<Vec<TLRecord>, _> = records_array
                    .iter()
                    .map(|v| serde_json::from_value(v.clone()))
                    .collect();
                match records {
                    Ok(records) => {
                        // Validate that these look like actual Tldraw records
                        if Self::validate_tldraw_records(&records) {
                            let mut store = HashMap::new();
                            for record in records {
                                let key = format!("{}:{}", record.effective_type_name(), record.id);
                                store.insert(key, record);
                            }
                            return Ok(TldrawSnapshot {
                                schema: value
                                    .get("schema")
                                    .and_then(|s| serde_json::from_value(s.clone()).ok()),
                                store: Some(store),
                            });
                        }
                    }
                    Err(_) => {}
                }
            }
        }

        // Strategy 2: Look for a "store" object containing records
        if let Some(store) = value.get("store") {
            if let Some(store_obj) = store.as_object() {
                let mut records = HashMap::new();
                for (key, val) in store_obj {
                    if let Ok(record) = serde_json::from_value::<TLRecord>(val.clone()) {
                        records.insert(key.clone(), record);
                    }
                }
                if !records.is_empty() {
                    // Validate that these look like actual Tldraw records
                    let records_vec: Vec<TLRecord> = records.values().cloned().collect();
                    if Self::validate_tldraw_records(&records_vec) {
                        return Ok(TldrawSnapshot {
                            schema: value
                                .get("schema")
                                .and_then(|s| serde_json::from_value(s.clone()).ok()),
                            store: Some(records),
                        });
                    }
                }
            }
        }

        // Strategy 3: Look for a "document" object with "store" inside
        if let Some(document) = value.get("document") {
            if let Some(store) = document.get("store") {
                if let Some(store_obj) = store.as_object() {
                    let mut records = HashMap::new();
                    for (key, val) in store_obj {
                        if let Ok(record) = serde_json::from_value::<TLRecord>(val.clone()) {
                            records.insert(key.clone(), record);
                        }
                    }
                    if !records.is_empty() {
                        // Validate that these look like actual Tldraw records
                        let records_vec: Vec<TLRecord> = records.values().cloned().collect();
                        if Self::validate_tldraw_records(&records_vec) {
                            return Ok(TldrawSnapshot {
                                schema: document
                                    .get("schema")
                                    .and_then(|s| serde_json::from_value(s.clone()).ok()),
                                store: Some(records),
                            });
                        }
                    }
                }
            }
        }

        // Strategy 4: Check if the entire object is a store-like object
        if let Some(obj) = value.as_object() {
            let mut records = HashMap::new();
            let mut is_store = false;
            for (key, val) in obj {
                if key.contains(':') && val.is_object() {
                    if let Ok(record) = serde_json::from_value::<TLRecord>(val.clone()) {
                        records.insert(key.clone(), record);
                        is_store = true;
                    }
                }
            }
            if is_store && !records.is_empty() {
                // Validate that these look like actual Tldraw records
                let records_vec: Vec<TLRecord> = records.values().cloned().collect();
                if Self::validate_tldraw_records(&records_vec) {
                    return Ok(TldrawSnapshot {
                        schema: None,
                        store: Some(records),
                    });
                }
            }
        }

        Err(
            "Could not extract records from the JSON structure. The file format is not recognized."
                .into(),
        )
    }

    /// Try to parse as flexible format
    pub fn from_json_flexible(json: &str) -> Result<Self, Box<dyn std::error::Error>> {
        // First try parsing as the flexible enum that handles multiple formats
        match serde_json::from_str::<TldrawData>(json) {
            Ok(data) => {
                match data {
                    TldrawData::File(file) => Ok(file.to_snapshot()),
                    TldrawData::Records(records) => {
                        // Validate records
                        if Self::validate_tldraw_records(&records) {
                            // Convert records array to snapshot
                            let mut store = HashMap::new();
                            for record in records {
                                let key = format!("{}:{}", record.effective_type_name(), record.id);
                                store.insert(key, record);
                            }
                            Ok(TldrawSnapshot {
                                schema: None,
                                store: Some(store),
                            })
                        } else {
                            Err("Records array does not contain valid Tldraw records".into())
                        }
                    }
                    TldrawData::Snapshot(snapshot) => Ok(snapshot),
                    TldrawData::Generic(value) => {
                        // Try to extract records from the generic JSON
                        Self::extract_records_from_generic(value)
                    }
                }
            }
            Err(e) => {
                // If parsing fails, try to parse as raw JSON to see the structure
                match serde_json::from_str::<serde_json::Value>(json) {
                    Ok(value) => {
                        eprintln!("Failed to parse Tldraw file. Expected one of:");
                        eprintln!(
                            "1. Full file format: {{tldrawFileFormatVersion, schema, records}}"
                        );
                        eprintln!("2. Records array: [record, record, ...]");
                        eprintln!("3. Snapshot format: {{schema, store}}");
                        eprintln!("");
                        eprintln!("Actual structure found:");
                        eprintln!("{}", serde_json::to_string_pretty(&value)?);
                        eprintln!("");
                        Err(Box::new(e))
                    }
                    Err(_) => Err(Box::new(e)),
                }
            }
        }
    }

    /// Serialize Tldraw snapshot to JSON string
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Get all shapes from the snapshot
    pub fn shapes(&self) -> Vec<TLRecord> {
        self.store
            .as_ref()
            .unwrap_or(&HashMap::new())
            .values()
            .filter(|record| record.effective_type_name() == "shape")
            .cloned()
            .collect()
    }

    /// Get all assets from the snapshot
    pub fn assets(&self) -> Vec<TLRecord> {
        self.store
            .as_ref()
            .unwrap_or(&HashMap::new())
            .values()
            .filter(|record| record.effective_type_name() == "asset")
            .cloned()
            .collect()
    }

    /// Get all pages from the snapshot
    pub fn pages(&self) -> Vec<TLRecord> {
        self.store
            .as_ref()
            .unwrap_or(&HashMap::new())
            .values()
            .filter(|record| record.effective_type_name() == "page")
            .cloned()
            .collect()
    }
}
