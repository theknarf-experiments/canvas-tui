use crate::buffer::Buffer;
use crate::canvas::CanvasDocument;
use crate::commands::{CommandRegistry, create_command_registry};
use crate::theme::Theme;
use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use ignore;
use image::{GenericImageView, imageops};
use ratatui::backend::Backend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::Paragraph;
use ratatui::{Frame, Terminal};
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Mode {
    Normal,
    Visual,
    Insert,
    Command(String), // The command being typed
    Help,
    FuzzyFinder,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeySequence {
    pub key: KeyCode,
    pub modifiers: KeyModifiers,
}

impl KeySequence {
    pub fn new(key: KeyCode, modifiers: KeyModifiers) -> Self {
        Self { key, modifiers }
    }

    pub fn simple(key: KeyCode) -> Self {
        Self::new(key, KeyModifiers::empty())
    }

    pub fn ctrl(key: KeyCode) -> Self {
        Self::new(key, KeyModifiers::CONTROL)
    }

    pub fn shift(key: KeyCode) -> Self {
        Self::new(key, KeyModifiers::SHIFT)
    }
}

impl std::fmt::Display for KeySequence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.modifiers.contains(KeyModifiers::CONTROL) {
            write!(f, "C-")?;
        }
        if self.modifiers.contains(KeyModifiers::ALT) {
            write!(f, "A-")?;
        }
        if self.modifiers.contains(KeyModifiers::SHIFT) {
            // For letters, show uppercase
            match self.key {
                KeyCode::Char(c) if c.is_ascii_lowercase() => {
                    write!(f, "{}", c.to_ascii_uppercase())?;
                }
                _ => write!(f, "{:?}", self.key)?,
            }
        } else {
            match self.key {
                KeyCode::Char(c) => write!(f, "{}", c)?,
                KeyCode::Left => write!(f, "<Left>")?,
                KeyCode::Right => write!(f, "<Right>")?,
                KeyCode::Up => write!(f, "<Up>")?,
                KeyCode::Down => write!(f, "<Down>")?,
                KeyCode::Enter => write!(f, "<Enter>")?,
                KeyCode::Backspace => write!(f, "<BS>")?,
                KeyCode::Esc => write!(f, "<Esc>")?,
                _ => write!(f, "{:?}", self.key)?,
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    // Navigation
    PanLeft,
    PanDown,
    PanUp,
    PanRight,
    ZoomIn,
    ZoomInFine,
    ZoomOut,
    ZoomOutFine,
    CenterViewport,
    JumpTop,
    JumpBottom,
    JumpLeft,
    JumpRight,

    // Mode switching
    EnterVisualMode,
    EnterInsertMode,
    EnterCommandMode,

    // File operations
    SaveCurrent,
    SaveAs(String),
    LoadFile(String),

    // Theme
    SetTheme(String),
    ListThemes,

    // Quit
    Quit,

    // Mapping commands
    MapKey {
        mode: Mode,
        from: KeySequence,
        to: KeySequence,
    },
    UnmapKey {
        mode: Mode,
        key: KeySequence,
    },
    ListMappings(Option<Mode>),

    // Fuzzy finder
    FuzzyFind,
}

impl Command {
    pub fn name(&self) -> &'static str {
        match self {
            Command::PanLeft => "pan_left",
            Command::PanDown => "pan_down",
            Command::PanUp => "pan_up",
            Command::PanRight => "pan_right",
            Command::ZoomIn => "zoom_in",
            Command::ZoomInFine => "zoom_in_fine",
            Command::ZoomOut => "zoom_out",
            Command::ZoomOutFine => "zoom_out_fine",
            Command::CenterViewport => "center_viewport",
            Command::JumpTop => "jump_top",
            Command::JumpBottom => "jump_bottom",
            Command::JumpLeft => "jump_left",
            Command::JumpRight => "jump_right",
            Command::EnterVisualMode => "enter_visual_mode",
            Command::EnterInsertMode => "enter_insert_mode",
            Command::EnterCommandMode => "enter_command_mode",
            Command::SaveCurrent => "save_current",
            Command::SaveAs(_) => "save_as",
            Command::LoadFile(_) => "load_file",
            Command::SetTheme(_) => "set_theme",
            Command::ListThemes => "list_themes",
            Command::Quit => "quit",
            Command::MapKey { .. } => "map_key",
            Command::UnmapKey { .. } => "unmap_key",
            Command::ListMappings(_) => "list_mappings",
            Command::FuzzyFind => "fuzzy_find",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Command::PanLeft => "Pan viewport left",
            Command::PanDown => "Pan viewport down",
            Command::PanUp => "Pan viewport up",
            Command::PanRight => "Pan viewport right",
            Command::ZoomIn => "Zoom in",
            Command::ZoomInFine => "Zoom in (fine)",
            Command::ZoomOut => "Zoom out",
            Command::ZoomOutFine => "Zoom out (fine)",
            Command::CenterViewport => "Center viewport on content",
            Command::JumpTop => "Jump to top",
            Command::JumpBottom => "Jump to bottom",
            Command::JumpLeft => "Jump to left edge",
            Command::JumpRight => "Jump to right edge",
            Command::EnterVisualMode => "Enter visual mode",
            Command::EnterInsertMode => "Enter insert mode",
            Command::EnterCommandMode => "Enter command mode",
            Command::SaveCurrent => "Save current document",
            Command::SaveAs(_) => "Save document as",
            Command::LoadFile(_) => "Load file",
            Command::SetTheme(_) => "Set color theme",
            Command::ListThemes => "List available themes",
            Command::Quit => "Quit the application",
            Command::MapKey { .. } => "Map a key sequence",
            Command::UnmapKey { .. } => "Unmap a key sequence",
            Command::ListMappings(_) => "List key mappings",
            Command::FuzzyFind => "Open fuzzy file finder",
        }
    }
}

#[derive(Debug, Clone)]
pub struct KeyMap {
    mappings: HashMap<(Mode, KeySequence), Command>,
}

impl KeyMap {
    pub fn new() -> Self {
        let mut mappings = HashMap::new();

        // Default keybindings for Normal mode
        let normal_mode = Mode::Normal;

        // Navigation
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('h'))),
            Command::PanLeft,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Left)),
            Command::PanLeft,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('j'))),
            Command::PanDown,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Down)),
            Command::PanDown,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('k'))),
            Command::PanUp,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Up)),
            Command::PanUp,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('l'))),
            Command::PanRight,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Right)),
            Command::PanRight,
        );

        // Zoom
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('+'))),
            Command::ZoomIn,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('='))),
            Command::ZoomIn,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::shift(KeyCode::Char('+'))),
            Command::ZoomInFine,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::shift(KeyCode::Char('='))),
            Command::ZoomInFine,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('-'))),
            Command::ZoomOut,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::shift(KeyCode::Char('-'))),
            Command::ZoomOutFine,
        );

        // Viewport control
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('c'))),
            Command::CenterViewport,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::ctrl(KeyCode::Char('g'))),
            Command::JumpTop,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('G'))),
            Command::JumpBottom,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('0'))),
            Command::JumpLeft,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('$'))),
            Command::JumpRight,
        );

        // Mode switching
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('v'))),
            Command::EnterVisualMode,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('i'))),
            Command::EnterInsertMode,
        );
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char(':'))),
            Command::EnterCommandMode,
        );

        // Quit (starts command mode with 'q')
        mappings.insert(
            (normal_mode.clone(), KeySequence::simple(KeyCode::Char('q'))),
            Command::Quit,
        );

        // Fuzzy finder
        mappings.insert(
            (normal_mode.clone(), KeySequence::ctrl(KeyCode::Char('f'))),
            Command::FuzzyFind,
        );

        Self { mappings }
    }

    pub fn get(&self, mode: &Mode, key: &KeySequence) -> Option<&Command> {
        self.mappings.get(&(mode.clone(), key.clone()))
    }

    pub fn insert(&mut self, mode: Mode, key: KeySequence, command: Command) {
        self.mappings.insert((mode, key), command);
    }

    pub fn remove(&mut self, mode: &Mode, key: &KeySequence) -> Option<Command> {
        self.mappings.remove(&(mode.clone(), key.clone()))
    }

    pub fn mappings_for_mode(&self, mode: &Mode) -> Vec<(&KeySequence, &Command)> {
        self.mappings
            .iter()
            .filter(|((m, _), _)| m == mode)
            .map(|((_, k), c)| (k, c))
            .collect()
    }

    pub fn all_mappings(&self) -> &HashMap<(Mode, KeySequence), Command> {
        &self.mappings
    }
}

pub struct App {
    pub buffers: Vec<Buffer>,
    pub current_buffer_index: usize,
    pub picker: ratatui_image::picker::Picker,
    pub image_protocols:
        std::collections::HashMap<usize, ratatui_image::protocol::StatefulProtocol>,
    pub image_viewport_cache: std::collections::HashMap<usize, (f64, f64, f64)>, // buffer_index -> (x, y, zoom)
    pub resource_image_cache: std::collections::HashMap<String, image::DynamicImage>, // resource_id -> image
    pub resource_protocols: std::collections::HashMap<String, ratatui_image::protocol::StatefulProtocol>, // resource_id -> protocol
    pub status_message: String,
    pub mode: Mode,
    pub selected_shapes: Vec<String>,
    pub command_history: Vec<String>,
    pub history_index: Option<usize>,
    pub theme: Theme,
    pub keymap: KeyMap,
    pub commands: CommandRegistry,
    // Tab completion state
    pub completion_candidates: Vec<String>,
    pub completion_index: Option<usize>,
    // Fuzzy finder state
    pub fuzzy_query: String,
    pub fuzzy_files: Vec<String>,
    pub fuzzy_matches: Vec<(String, i64)>, // (file_path, score)
    pub fuzzy_selected: usize,
}

impl App {
    pub fn new() -> Self {
        Self {
            buffers: vec![Buffer::empty()],
            current_buffer_index: 0,
            picker: ratatui_image::picker::Picker::from_query_stdio()
                .unwrap_or_else(|_| ratatui_image::picker::Picker::from_fontsize((8, 16))),
            image_protocols: std::collections::HashMap::new(),
            image_viewport_cache: std::collections::HashMap::new(),
            resource_image_cache: std::collections::HashMap::new(),
            resource_protocols: std::collections::HashMap::new(),
            status_message:
                "h/j/k/l pan, +/- zoom (Shift+/- fine), v visual, i insert, : command, q quit"
                    .to_string(),
            mode: Mode::Normal,
            selected_shapes: Vec::new(),
            command_history: Vec::new(),
            history_index: None,
            theme: Theme::default(),
            keymap: KeyMap::new(),
            commands: create_command_registry(),
            completion_candidates: Vec::new(),
            completion_index: None,
            fuzzy_query: String::new(),
            fuzzy_files: Vec::new(),
            fuzzy_matches: Vec::new(),
            fuzzy_selected: 0,
        }
    }

    /// Get the current buffer
    pub fn current_buffer(&self) -> Option<&Buffer> {
        self.buffers.get(self.current_buffer_index)
    }

    /// Get mutable reference to current buffer
    pub fn current_buffer_mut(&mut self) -> Option<&mut Buffer> {
        self.buffers.get_mut(self.current_buffer_index)
    }

    pub fn load_ocif_file(&mut self, path: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(&path)?;
        let document = CanvasDocument::load_ocif(&content)?;
        let new_buffer = Buffer::new_document(Some(document), Some(path.clone()));

        // If we have only one empty buffer, replace it; otherwise push a new one
        if self.buffers.len() == 1 && self.buffers[0].document().is_none() {
            self.buffers[0] = new_buffer;
            self.current_buffer_index = 0;
        } else {
            self.buffers.push(new_buffer);
            self.current_buffer_index = self.buffers.len() - 1;
        }

        self.center_viewport_on_content();
        self.status_message = format!("Loaded OCIF file: {}", path.display());
        Ok(())
    }

    pub fn load_tldraw_file(&mut self, path: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(&path)?;
        let document = CanvasDocument::load_tldraw(&content)?;
        let new_buffer = Buffer::new_document(Some(document), Some(path.clone()));

        // If we have only one empty buffer, replace it; otherwise push a new one
        if self.buffers.len() == 1 && self.buffers[0].document().is_none() {
            self.buffers[0] = new_buffer;
            self.current_buffer_index = 0;
        } else {
            self.buffers.push(new_buffer);
            self.current_buffer_index = self.buffers.len() - 1;
        }

        self.center_viewport_on_content();
        self.status_message = format!("Loaded Tldraw file: {}", path.display());
        Ok(())
    }

    pub fn load_image_file(&mut self, path: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
        // Load image using the image crate
        let dyn_img = image::ImageReader::open(&path)?.decode()?;

        // Create protocol using picker (handles resizing, encoding, protocol selection)
        let protocol = self.picker.new_resize_protocol(dyn_img.clone());

        let new_buffer = Buffer::new_image(dyn_img, Some(path.clone()));

        // If we have only one empty buffer, replace it; otherwise push a new one
        let buffer_index = if self.buffers.len() == 1 && matches!(self.buffers[0], Buffer::Empty) {
            self.buffers[0] = new_buffer;
            0
        } else {
            self.buffers.push(new_buffer);
            self.buffers.len() - 1
        };

        // Store the protocol for this buffer
        self.image_protocols.insert(buffer_index, protocol);
        self.current_buffer_index = buffer_index;

        self.status_message = format!("Loaded image file: {}", path.display());
        Ok(())
    }

    pub fn center_viewport_on_content(&mut self) {
        if let Some(buffer) = self.buffers.get_mut(self.current_buffer_index) {
            match buffer {
                Buffer::Document {
                    document, viewport, ..
                } => {
                    if let Some(document) = document {
                        if let Some((min_x, min_y, max_x, max_y)) = document.get_bounds() {
                            let center_x = (min_x + max_x) / 2.0;
                            let center_y = (min_y + max_y) / 2.0;
                            let content_width = max_x - min_x;
                            let content_height = max_y - min_y;

                            // Calculate zoom to fit content in viewport, but don't zoom out too much
                            let zoom_x = viewport.width as f64 / content_width;
                            let zoom_y = viewport.height as f64 / content_height;
                            let fit_zoom = zoom_x.min(zoom_y);

                            // For complex documents, use a minimum zoom level to show more detail
                            // If content is very spread out, use at least 0.02 zoom, otherwise fit it
                            let zoom = if fit_zoom < 0.02 {
                                0.02 // Minimum zoom to show some detail
                            } else {
                                fit_zoom.min(1.0) // Don't zoom in more than 1:1
                            };

                            viewport.x = center_x - (viewport.width as f64 / 2.0) / zoom;
                            viewport.y = center_y - (viewport.height as f64 / 2.0) / zoom;
                            viewport.zoom = zoom;
                        }
                    }
                }
                Buffer::Image {
                    image_data,
                    viewport,
                    ..
                } => {
                    // For images, center the viewport and set zoom to fit the image
                    let (img_width, img_height) = image_data.dimensions();

                    // Calculate zoom to fit image in viewport
                    let zoom_x = viewport.width as f64 / img_width as f64;
                    let zoom_y = viewport.height as f64 / img_height as f64;
                    let fit_zoom = zoom_x.min(zoom_y);

                    // Use the fit zoom, but don't zoom in more than 1:1 for images
                    let zoom = fit_zoom.min(1.0);

                    // Center the image
                    viewport.x = 0.0;
                    viewport.y = 0.0;
                    viewport.zoom = zoom;
                }
                _ => {}
            }
        }
    }

    /// Load an image from a resource, caching it for reuse
    fn load_resource_image(
        &mut self,
        resource_id: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Check if already cached
        if self.resource_image_cache.contains_key(resource_id) {
            return Ok(());
        }

        // Get the resource from the current document
        if let Some(buffer) = self.current_buffer() {
            if let Some(doc) = buffer.document() {
                match doc {
                    crate::canvas::CanvasDocument::Tldraw(snapshot) => {
                        // Handle tldraw assets
                        let assets = snapshot.assets();
                        if let Some(asset) = assets.iter().find(|a| a.id == resource_id) {
                            // Extract image data from asset properties
                            if let Some(props) = asset.properties.get("props").and_then(|v| v.as_object()) {
                                if let Some(src) = props.get("src").and_then(|v| v.as_str()) {
                                    // Parse data URL (e.g., "data:image/png;base64,...")
                                    let img = if src.starts_with("data:") {
                                        // Extract base64 part after comma
                                        if let Some(comma_pos) = src.find(',') {
                                            let base64_data = &src[comma_pos + 1..];
                                            use base64::Engine;
                                            let bytes = base64::engine::general_purpose::STANDARD
                                                .decode(base64_data)?;
                                            image::load_from_memory(&bytes)?
                                        } else {
                                            return Err("Invalid data URL format".into());
                                        }
                                    } else {
                                        // URL to external image
                                        return Err("External image URLs not supported yet".into());
                                    };

                                    // Cache the image
                                    self.resource_image_cache
                                        .insert(resource_id.to_string(), img.clone());

                                    // Create and cache protocol
                                    let protocol = self.picker.new_resize_protocol(img);
                                    self.resource_protocols
                                        .insert(resource_id.to_string(), protocol);

                                    return Ok(());
                                }
                            }
                        }
                    }
                    _ => {
                        // Handle OCIF resources
                        let resources = doc.get_resources();
                        if let Some(resource) = resources.get(resource_id) {
                            // Try to load from first representation
                            if let Some(repr) = resource.representations.first() {
                                let img = if let Some(location) = &repr.location {
                                    // Load from file path
                                    image::ImageReader::open(location)?.decode()?
                                } else if let Some(content) = &repr.content {
                                    // Decode from base64 inline content
                                    use base64::Engine;
                                    let bytes =
                                        base64::engine::general_purpose::STANDARD.decode(content)?;
                                    image::load_from_memory(&bytes)?
                                } else {
                                    return Err("Resource has no location or content".into());
                                };

                                // Cache the image
                                self.resource_image_cache
                                    .insert(resource_id.to_string(), img.clone());

                                // Create and cache protocol
                                let protocol = self.picker.new_resize_protocol(img);
                                self.resource_protocols
                                    .insert(resource_id.to_string(), protocol);

                                return Ok(());
                            }
                        }
                    }
                }
            }
        }

        Err(format!("Resource '{}' not found", resource_id).into())
    }

    pub fn run<B: Backend>(mut self, terminal: &mut Terminal<B>) -> io::Result<()> {
        loop {
            terminal.draw(|f| self.ui(f))?;

            if let Event::Key(key) = event::read()? {
                let should_exit = match self.mode.clone() {
                    Mode::Normal => {
                        self.handle_normal_mode(key);
                        false
                    }
                    Mode::Visual => {
                        self.handle_visual_mode(key);
                        false
                    }
                    Mode::Insert => {
                        self.handle_insert_mode(key);
                        false
                    }
                    Mode::Command(ref cmd) => self.handle_command_mode(key, cmd.clone()),
                    Mode::FuzzyFinder => {
                        self.handle_fuzzy_finder_mode(key);
                        false
                    }
                    Mode::Help => {
                        // Any key exits help mode
                        self.mode = Mode::Normal;
                        self.status_message = "h/j/k/l pan, +/- zoom (Shift+/- fine), v visual, i insert, : command, q quit".to_string();
                        // Restore previous document if it existed
                        false
                    }
                };

                if should_exit {
                    return Ok(());
                }
            }
        }
    }

    fn handle_normal_mode(&mut self, key: crossterm::event::KeyEvent) {
        let key_seq = KeySequence::new(key.code, key.modifiers);

        if let Some(command) = self.keymap.get(&self.mode, &key_seq).cloned() {
            self.execute_command_from_keymap(&command);
        }
    }

    fn execute_command_from_keymap(&mut self, command: &Command) {
        match command {
            Command::PanLeft => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.x -= 10.0 / viewport.zoom;
                }
            }
            Command::PanDown => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.y += 10.0 / viewport.zoom;
                }
            }
            Command::PanUp => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.y -= 10.0 / viewport.zoom;
                }
            }
            Command::PanRight => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.x += 10.0 / viewport.zoom;
                }
            }
            Command::ZoomIn => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.zoom *= 1.2;
                }
            }
            Command::ZoomInFine => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.zoom *= 1.1;
                }
            }
            Command::ZoomOut => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.zoom /= 1.2;
                }
            }
            Command::ZoomOutFine => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.zoom /= 1.1;
                }
            }
            Command::CenterViewport => {
                self.center_viewport_on_content();
                self.status_message = "Viewport centered on content".to_string();
            }
            Command::JumpTop => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.y = 0.0;
                    self.status_message = "Jumped to top".to_string();
                }
            }
            Command::JumpBottom => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.y = 1000.0;
                    self.status_message = "Jumped to bottom".to_string();
                }
            }
            Command::JumpLeft => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.x = 0.0;
                    self.status_message = "Jumped to left".to_string();
                }
            }
            Command::JumpRight => {
                if let Some(viewport) = self.current_buffer_mut().and_then(|b| b.viewport_mut()) {
                    viewport.x = 1000.0;
                    self.status_message = "Jumped to right".to_string();
                }
            }
            Command::EnterVisualMode => {
                self.mode = Mode::Visual;
                self.status_message =
                    "Select shapes with mouse, d delete, y copy, Esc normal".to_string();
            }
            Command::EnterInsertMode => {
                self.mode = Mode::Insert;
                self.status_message = "Edit text shapes, Esc normal".to_string();
            }
            Command::EnterCommandMode => {
                self.mode = Mode::Command(String::new());
                self.history_index = None;
                self.status_message = "".to_string();
            }
            Command::Quit => {
                self.mode = Mode::Command("q".to_string());
                self.status_message = "".to_string();
            }
            Command::FuzzyFind => {
                self.enter_fuzzy_finder();
            }
            _ => {
                // Handle other commands that might be added later
            }
        }
    }

    fn execute_command(&mut self, cmd: &str) -> bool {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        if parts.is_empty() {
            return false;
        }

        let command_name = parts[0];
        let args = &parts[1..];

        // Find the command name to execute (check primary name first, then aliases)
        let found_command = if self.commands.contains_key(command_name) {
            Some(command_name.to_string())
        } else {
            // Check aliases - collect command names that have this alias
            let mut matching_names = Vec::new();
            for (name, cmd_impl) in &self.commands {
                if cmd_impl.aliases().contains(&command_name) {
                    matching_names.push(name.clone());
                }
            }
            matching_names.first().cloned()
        };

        if let Some(cmd_name) = found_command {
            let executor = self.commands[&cmd_name].execute(args);
            return executor(self);
        }

        self.status_message = format!("Unknown command '{}'", cmd);
        false
    }

    fn handle_visual_mode(&mut self, key: crossterm::event::KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.status_message =
                    "NORMAL: h/j/k/l pan, +/- zoom (Shift+/- fine), v visual, : command, q quit"
                        .to_string();
            }
            KeyCode::Char('d') => {
                // Delete selected shapes
                self.status_message = "Deleted selected shapes".to_string();
                self.selected_shapes.clear();
            }
            KeyCode::Char('y') => {
                // Copy selected shapes
                self.status_message = "Copied selected shapes".to_string();
            }
            KeyCode::Char('p') => {
                // Paste shapes
                self.status_message = "Pasted shapes".to_string();
            }
            _ => {}
        }
    }

    fn handle_insert_mode(&mut self, key: crossterm::event::KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.status_message = "NORMAL: h/j/k/l pan, +/- zoom (Shift+/- fine), v visual, i insert, : command, q quit".to_string();
            }
            _ => {
                // Handle text editing - simplified for now
                self.status_message = "Text editing not fully implemented".to_string();
            }
        }
    }

    fn handle_fuzzy_finder_mode(&mut self, key: crossterm::event::KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.mode = Mode::Normal;
                self.status_message = "NORMAL: h/j/k/l pan, +/- zoom (Shift+/- fine), v visual, i insert, : command, q quit".to_string();
            }
            KeyCode::Enter => {
                if !self.fuzzy_matches.is_empty() && self.fuzzy_selected < self.fuzzy_matches.len()
                {
                    let selected_file = self.fuzzy_matches[self.fuzzy_selected].0.clone();
                    self.mode = Mode::Normal;
                    self.status_message = format!("Selected: {}", selected_file);
                    // Open the file
                    let path = std::path::PathBuf::from(&selected_file);
                    if path.exists() {
                        match std::fs::read_to_string(&path) {
                            Ok(content) => {
                                match serde_json::from_str::<serde_json::Value>(&content) {
                                    Ok(json) => {
                                        if json.get("nodes").is_some() {
                                            // OCIF
                                            match self.load_ocif_file(path) {
                                                Ok(_) => {
                                                    self.status_message = format!(
                                                        "Loaded OCIF file '{}'",
                                                        selected_file
                                                    )
                                                }
                                                Err(e) => {
                                                    self.status_message =
                                                        format!("Error loading OCIF file: {}", e)
                                                }
                                            }
                                        } else if json.get("records").is_some()
                                            || json.get("store").is_some()
                                            || json.get("document").is_some()
                                        {
                                            // Tldraw
                                            match self.load_tldraw_file(path) {
                                                Ok(_) => {
                                                    self.status_message = format!(
                                                        "Loaded Tldraw file '{}'",
                                                        selected_file
                                                    )
                                                }
                                                Err(e) => {
                                                    self.status_message =
                                                        format!("Error loading Tldraw file: {}", e)
                                                }
                                            }
                                        } else {
                                            self.status_message = format!(
                                                "Unknown JSON format in '{}'",
                                                selected_file
                                            );
                                        }
                                    }
                                    Err(_) => {
                                        self.status_message =
                                            format!("File '{}' is not valid JSON", selected_file);
                                    }
                                }
                            }
                            Err(e) => {
                                self.status_message =
                                    format!("Error reading file '{}': {}", selected_file, e);
                            }
                        }
                    } else {
                        self.status_message = format!("File '{}' not found", selected_file);
                    }
                }
            }
            KeyCode::Up => {
                if self.fuzzy_selected > 0 {
                    self.fuzzy_selected -= 1;
                }
            }
            KeyCode::Down => {
                if self.fuzzy_selected < self.fuzzy_matches.len().saturating_sub(1) {
                    self.fuzzy_selected += 1;
                }
            }
            KeyCode::Char(c) => {
                self.fuzzy_query.push(c);
                self.update_fuzzy_matches();
            }
            KeyCode::Backspace => {
                self.fuzzy_query.pop();
                self.update_fuzzy_matches();
            }
            _ => {}
        }
    }

    pub fn enter_fuzzy_finder(&mut self) {
        self.mode = Mode::FuzzyFinder;
        self.fuzzy_query.clear();
        self.fuzzy_selected = 0;
        self.populate_fuzzy_files();
        self.update_fuzzy_matches();
        self.status_message =
            "Fuzzy finder: type to search, Enter to select, Esc to cancel".to_string();
    }

    fn populate_fuzzy_files(&mut self) {
        self.fuzzy_files.clear();
        let walker = ignore::WalkBuilder::new(".").build();
        for result in walker {
            if let Ok(entry) = result {
                if entry.file_type().map_or(false, |ft| ft.is_file()) {
                    if let Some(path_str) = entry.path().to_str() {
                        self.fuzzy_files.push(path_str.to_string());
                    }
                }
            }
        }
    }

    fn update_fuzzy_matches(&mut self) {
        self.fuzzy_matches.clear();
        if self.fuzzy_query.is_empty() {
            // Show all files if no query
            for file in &self.fuzzy_files {
                self.fuzzy_matches.push((file.clone(), 0));
            }
        } else {
            use fuzzy_matcher::FuzzyMatcher;
            let matcher = fuzzy_matcher::skim::SkimMatcherV2::default();
            for file in &self.fuzzy_files {
                if let Some(score) = matcher.fuzzy_match(file, &self.fuzzy_query) {
                    self.fuzzy_matches.push((file.clone(), score));
                }
            }
            // Sort by score descending
            self.fuzzy_matches.sort_by(|a, b| b.1.cmp(&a.1));
        }
        self.fuzzy_selected = 0;
    }

    fn handle_command_mode(
        &mut self,
        key: crossterm::event::KeyEvent,
        current_cmd: String,
    ) -> bool {
        match key.code {
            KeyCode::Enter => {
                // Add command to history if it's not empty and not already the last command
                if !current_cmd.is_empty() {
                    if self.command_history.last() != Some(&current_cmd) {
                        self.command_history.push(current_cmd.clone());
                    }
                }
                let should_exit = self.execute_command(&current_cmd);
                self.mode = Mode::Normal;
                self.history_index = None;
                // Reset completion state
                self.completion_candidates.clear();
                self.completion_index = None;
                should_exit
            }
            KeyCode::Backspace => {
                if current_cmd.is_empty() {
                    self.mode = Mode::Normal;
                    self.status_message =
                        "h/j/k/l pan, +/- zoom, v visual, i insert, : command, q quit".to_string();
                    self.history_index = None;
                } else {
                    let new_cmd = current_cmd[..current_cmd.len().saturating_sub(1)].to_string();
                    self.mode = Mode::Command(new_cmd);
                    self.history_index = None; // Reset history navigation when editing
                }
                // Reset completion state when editing
                self.completion_candidates.clear();
                self.completion_index = None;
                false
            }
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.status_message =
                    "h/j/k/l pan, +/- zoom, v visual, i insert, : command, q quit".to_string();
                self.history_index = None;
                // Reset completion state
                self.completion_candidates.clear();
                self.completion_index = None;
                false
            }
            KeyCode::Tab => {
                self.handle_tab_completion(&current_cmd);
                false
            }
            KeyCode::Up => {
                if self.command_history.is_empty() {
                    false
                } else {
                    let new_index = match self.history_index {
                        None => self.command_history.len().saturating_sub(1),
                        Some(idx) if idx > 0 => idx - 1,
                        Some(_) => 0,
                    };
                    self.history_index = Some(new_index);
                    let cmd = self.command_history[new_index].clone();
                    self.mode = Mode::Command(cmd);
                    // Reset completion state when navigating history
                    self.completion_candidates.clear();
                    self.completion_index = None;
                    false
                }
            }
            KeyCode::Down => {
                if let Some(idx) = self.history_index {
                    if idx + 1 < self.command_history.len() {
                        let new_index = idx + 1;
                        self.history_index = Some(new_index);
                        let cmd = self.command_history[new_index].clone();
                        self.mode = Mode::Command(cmd);
                    } else {
                        // At the end, go back to empty command
                        self.history_index = None;
                        self.mode = Mode::Command(String::new());
                    }
                }
                // Reset completion state when navigating history
                self.completion_candidates.clear();
                self.completion_index = None;
                false
            }
            KeyCode::Char(c) => {
                let new_cmd = format!("{}{}", current_cmd, c);
                self.mode = Mode::Command(new_cmd);
                self.history_index = None; // Reset history navigation when typing
                // Reset completion state when typing
                self.completion_candidates.clear();
                self.completion_index = None;
                false
            }
            _ => false,
        }
    }

    pub fn show_mappings(&mut self, mode: Option<Mode>) {
        let mappings = if let Some(mode) = mode {
            self.keymap.mappings_for_mode(&mode)
        } else {
            self.keymap
                .all_mappings()
                .iter()
                .map(|((_, k), c)| (k, c))
                .collect()
        };

        let mut lines = Vec::new();
        for (key, command) in mappings {
            lines.push(format!("{} -> {}", key, command.name()));
        }

        if lines.is_empty() {
            self.status_message = "No mappings found".to_string();
        } else {
            self.status_message = format!("Mappings: {}", lines.join(", "));
        }
    }

    pub fn handle_map_command(&mut self, args: &[&str]) {
        if args.len() < 2 {
            self.status_message = "Usage: map <mode> <key> <command> or :nmap <key> <command>. Use :map to list mappings.".to_string();
            return;
        }

        let (mode, key_str, command_str) = if args.len() == 3 {
            // :map <mode> <key> <command>
            let mode = match args[0] {
                "n" => Mode::Normal,
                "v" => Mode::Visual,
                "i" => Mode::Insert,
                "c" => Mode::Command("".to_string()),
                _ => {
                    self.status_message = format!("Invalid mode '{}'. Use n, v, i, or c.", args[0]);
                    return;
                }
            };
            (mode, args[1], args[2])
        } else {
            self.status_message = "Usage: map <mode> <key> <command> or :nmap <key> <command>. Use :map to list mappings.".to_string();
            return;
        };

        // Parse the key sequence
        let key_seq = self.parse_key_sequence(key_str);
        if key_seq.is_none() {
            self.status_message = format!("Invalid key sequence '{}'", key_str);
            return;
        }
        let key_seq = key_seq.unwrap();

        // For now, we'll just map to existing commands. In a full implementation,
        // we'd parse command_str to create new Command instances.
        let command = match command_str {
            "pan_left" => Command::PanLeft,
            "pan_right" => Command::PanRight,
            "pan_up" => Command::PanUp,
            "pan_down" => Command::PanDown,
            "zoom_in" => Command::ZoomIn,
            "zoom_out" => Command::ZoomOut,
            "center_viewport" => Command::CenterViewport,
            "enter_visual_mode" => Command::EnterVisualMode,
            "enter_insert_mode" => Command::EnterInsertMode,
            "enter_command_mode" => Command::EnterCommandMode,
            "quit" => Command::Quit,
            _ => {
                self.status_message = format!("Unknown command '{}'", command_str);
                return;
            }
        };

        self.keymap.insert(mode.clone(), key_seq, command);
        self.status_message = format!("Mapped {} to {} in {:?} mode", key_str, command_str, mode);
    }

    pub fn handle_unmap_command(&mut self, args: &[&str], mode_override: Option<Mode>) {
        if args.is_empty() {
            self.status_message = "Usage: unmap <key>. Use :map to list mappings.".to_string();
            return;
        }

        let key_str = args[0];
        let key_seq = self.parse_key_sequence(key_str);
        if key_seq.is_none() {
            self.status_message = format!("Invalid key sequence '{}'", key_str);
            return;
        }
        let key_seq = key_seq.unwrap();

        let mode = mode_override.unwrap_or(Mode::Normal);

        if self.keymap.remove(&mode, &key_seq).is_some() {
            self.status_message = format!("Unmapped {} in {:?} mode", key_str, mode);
        } else {
            self.status_message = format!("No mapping found for {} in {:?} mode", key_str, mode);
        }
    }

    fn handle_tab_completion(&mut self, current_cmd: &str) {
        // Parse the current command to determine what to complete
        let parts: Vec<&str> = current_cmd.split_whitespace().collect();

        if current_cmd.ends_with(' ') || parts.len() > 1 {
            // We're completing arguments for a command
            if parts.is_empty() {
                // This shouldn't happen if it ends with space, but just in case
                self.completion_candidates.clear();
                return;
            }

            let command_name = parts[0].strip_prefix(':').unwrap_or(parts[0]);
            match command_name {
                "e" | "edit" => {
                    // File completion
                    self.completion_candidates = self.get_file_completion_candidates();
                }
                "colorscheme" => {
                    // Theme completion
                    self.completion_candidates = Theme::available_themes()
                        .iter()
                        .map(|s| s.to_string())
                        .collect();
                }
                _ => {
                    // For other commands, no completion
                    self.completion_candidates.clear();
                    return;
                }
            }
        } else {
            // We're completing a command name (could be partial)
            let partial = parts
                .get(0)
                .copied()
                .unwrap_or("")
                .strip_prefix(':')
                .unwrap_or("");
            let all_commands: Vec<String> = self.commands.keys().map(|s| s.to_string()).collect();
            self.completion_candidates = all_commands
                .into_iter()
                .filter(|cmd| cmd.starts_with(partial))
                .collect();
        }

        if self.completion_candidates.is_empty() {
            return;
        }

        // Sort candidates for consistent behavior
        self.completion_candidates.sort();

        // Cycle through candidates
        let current_index = self.completion_index.unwrap_or(0);
        let completed_index = if self.completion_index.is_none() {
            0
        } else {
            (current_index + 1) % self.completion_candidates.len()
        };
        self.completion_index = Some(completed_index);

        let completed = &self.completion_candidates[completed_index];

        // Build the new command
        let parts: Vec<&str> = current_cmd.split_whitespace().collect();

        let new_cmd = if current_cmd.ends_with(' ') {
            // Command ends with space, so we're completing arguments - append the completion
            format!("{}{}", current_cmd, completed)
        } else if parts.is_empty() {
            // Completing command name from empty command
            completed.clone()
        } else {
            // Completing command name or last argument - replace the last part
            let mut new_parts: Vec<String> = parts
                .iter()
                .take(parts.len() - 1)
                .map(|s| s.to_string())
                .collect();
            new_parts.push(completed.clone());
            new_parts.join(" ")
        };

        self.mode = Mode::Command(new_cmd);
    }

    fn get_file_completion_candidates(&self) -> Vec<String> {
        use std::fs;

        let current_dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        let mut candidates = Vec::new();

        if let Ok(entries) = fs::read_dir(&current_dir) {
            for entry in entries.flatten() {
                if let Ok(file_name) = entry.file_name().into_string() {
                    candidates.push(file_name);
                }
            }
        }

        candidates
    }

    fn parse_key_sequence(&self, s: &str) -> Option<KeySequence> {
        // Simple parser for key sequences like "C-a", "S-x", "<Space>", etc.
        if s.starts_with("C-") && s.len() == 3 {
            let ch = s.chars().nth(2)?;
            Some(KeySequence::ctrl(KeyCode::Char(ch)))
        } else if s.starts_with("S-") && s.len() == 3 {
            let ch = s.chars().nth(2)?;
            Some(KeySequence::shift(KeyCode::Char(ch)))
        } else if s == "<Space>" {
            Some(KeySequence::simple(KeyCode::Char(' ')))
        } else if s == "<Enter>" {
            Some(KeySequence::simple(KeyCode::Enter))
        } else if s == "<Esc>" {
            Some(KeySequence::simple(KeyCode::Esc))
        } else if s == "<BS>" {
            Some(KeySequence::simple(KeyCode::Backspace))
        } else if s.len() == 1 {
            let ch = s.chars().next()?;
            Some(KeySequence::simple(KeyCode::Char(ch)))
        } else {
            None
        }
    }

    fn ui(&mut self, f: &mut Frame) {
        let size = f.area();

        // Determine if we need to show completion
        let show_completion =
            !self.completion_candidates.is_empty() && matches!(self.mode, Mode::Command(_));

        // Update viewport sizes for all buffers that have viewports
        let bottom_height = if show_completion { 3 } else { 2 }; // Info line + completion line (if shown) + command line
        for buffer in &mut self.buffers {
            if let Some(viewport) = buffer.viewport_mut() {
                viewport.width = size.width;
                viewport.height = size.height.saturating_sub(bottom_height);
            }
        }

        let mut constraints = vec![
            Constraint::Min(1),    // Canvas
            Constraint::Length(1), // Info line
        ];

        if show_completion {
            constraints.push(Constraint::Length(1)); // Completion line
        }

        constraints.push(Constraint::Length(1)); // Command line

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints(constraints)
            .split(size);

        // Canvas area - render current buffer
        let canvas_area = chunks[0];
        if self.current_buffer_index < self.buffers.len() {
            if let Some(Buffer::Image {
                image_data,
                viewport,
                ..
            }) = self.buffers.get(self.current_buffer_index)
            {
                // Check if viewport has changed since last render
                let current_viewport_state = (viewport.x, viewport.y, viewport.zoom);
                let viewport_changed = self
                    .image_viewport_cache
                    .get(&self.current_buffer_index)
                    .map_or(true, |cached| cached != &current_viewport_state);

                // Only recreate protocol if viewport has changed
                if viewport_changed {
                    // For image buffers, handle zoom and pan properly
                    // Resize image based on zoom level
                    let resized_image = if (viewport.zoom - 1.0).abs() > 0.01 {
                        // Avoid floating point precision issues
                        let scale = viewport.zoom;
                        let new_width =
                            ((image_data.width() as f64 * scale).max(1.0) as u32).min(10000); // Reasonable max to prevent memory issues
                        let new_height =
                            ((image_data.height() as f64 * scale).max(1.0) as u32).min(10000);
                        let resized = image::imageops::resize(
                            image_data,
                            new_width,
                            new_height,
                            image::imageops::FilterType::Lanczos3,
                        );
                        image::DynamicImage::from(resized)
                    } else {
                        image_data.clone()
                    };

                    // Calculate pan offset in pixels (viewport coordinates scaled by zoom)
                    let pan_x = (viewport.x * viewport.zoom) as f64;
                    let pan_y = (viewport.y * viewport.zoom) as f64;

                    // Handle cropping when image moves outside bounds (left or top)
                    let needs_cropping = pan_x < 0.0 || pan_y < 0.0;

                    if needs_cropping {
                        let img_width = resized_image.width();
                        let img_height = resized_image.height();

                        // Calculate crop amounts for left and top
                        let left_crop = if pan_x < 0.0 { (-pan_x) as u32 } else { 0 };
                        let top_crop = if pan_y < 0.0 { (-pan_y) as u32 } else { 0 };

                        // Ensure we don't crop more than available
                        let safe_left_crop = left_crop.min(img_width);
                        let safe_top_crop = top_crop.min(img_height);

                        let crop_width = img_width.saturating_sub(safe_left_crop);
                        let crop_height = img_height.saturating_sub(safe_top_crop);

                        if crop_width > 0 && crop_height > 0 {
                            // Crop the image from left and/or top
                            let cropped = imageops::crop_imm(
                                &resized_image,
                                safe_left_crop,
                                safe_top_crop,
                                crop_width,
                                crop_height,
                            )
                            .to_image();
                            let cropped_image = image::DynamicImage::ImageRgba8(cropped);

                            // Create protocol with cropped image
                            let protocol = self.picker.new_resize_protocol(cropped_image);
                            self.image_protocols
                                .insert(self.current_buffer_index, protocol);
                        } else {
                            // No valid cropping possible, fall back to original
                            let protocol = self.picker.new_resize_protocol(resized_image);
                            self.image_protocols
                                .insert(self.current_buffer_index, protocol);
                        }
                    } else {
                        // No cropping needed, use original pan logic
                        let protocol = self.picker.new_resize_protocol(resized_image);
                        self.image_protocols
                            .insert(self.current_buffer_index, protocol);
                    }

                    // Update cache with new viewport state
                    self.image_viewport_cache
                        .insert(self.current_buffer_index, current_viewport_state);
                }

                // Calculate final render area (this is always needed regardless of protocol update)
                let pan_x = (viewport.x * viewport.zoom) as f64;
                let pan_y = (viewport.y * viewport.zoom) as f64;
                let pan_x_i16 = pan_x as i16;
                let pan_y_i16 = pan_y as i16;

                let final_x = canvas_area.x as i16 + pan_x_i16.max(0);
                let final_y = canvas_area.y as i16 + pan_y_i16.max(0);
                let final_area = ratatui::layout::Rect::new(
                    final_x as u16,
                    final_y as u16,
                    canvas_area.width,
                    canvas_area.height,
                );

                // Use stateful rendering for images
                let image = ratatui_image::StatefulImage::default();
                if let Some(protocol) = self.image_protocols.get_mut(&self.current_buffer_index) {
                    f.render_stateful_widget(image, final_area, protocol);
                }
            } else if let Some(buffer) = self.buffers.get(self.current_buffer_index) {
                // Use regular rendering for other buffer types
                buffer.render(
                    canvas_area,
                    f.buffer_mut(),
                    &self.theme,
                    &self.commands,
                    &self.keymap,
                );

                // Render images embedded in canvas documents
                let image_placements = buffer.get_image_placements(canvas_area);

                // Extract viewport before the loop to avoid borrow checker issues
                let viewport_state = if let Some(Buffer::Document { viewport, .. }) =
                    self.buffers.get(self.current_buffer_index)
                {
                    Some((viewport.x, viewport.y, viewport.zoom))
                } else {
                    None
                };

                if let Some((vp_x, vp_y, vp_zoom)) = viewport_state {
                    for (placement, _) in image_placements {
                        // Load the original image if not cached
                        if let Err(e) = self.load_resource_image(&placement.resource_id) {
                            eprintln!("Failed to load resource {}: {}", placement.resource_id, e);
                            continue;
                        }

                        // Get the original image
                        let Some(original_image) = self.resource_image_cache.get(&placement.resource_id).cloned() else {
                            continue;
                        };

                        // Viewport-specific cache key - includes zoom and pan
                        let viewport_key = format!("{}:{}:{}:{}",
                            placement.resource_id, vp_x, vp_y, vp_zoom);

                        // Check if we need to recreate the protocol
                        let needs_update = !self.resource_protocols.contains_key(&viewport_key);

                        if needs_update {
                            // Resize image based on zoom (same as standalone images)
                            let resized_image = if (vp_zoom - 1.0).abs() > 0.01 {
                                let scale = vp_zoom;
                                let new_width = ((original_image.width() as f64 * scale).max(1.0) as u32).min(10000);
                                let new_height = ((original_image.height() as f64 * scale).max(1.0) as u32).min(10000);
                                let resized = image::imageops::resize(
                                    &original_image,
                                    new_width,
                                    new_height,
                                    image::imageops::FilterType::Lanczos3,
                                );
                                image::DynamicImage::from(resized)
                            } else {
                                original_image.clone()
                            };

                            // Calculate pan offset in pixels (viewport coordinates scaled by zoom)
                            let pan_x = (placement.canvas_x - vp_x) * vp_zoom;
                            let pan_y = (placement.canvas_y - vp_y) * vp_zoom;

                            // Handle cropping when image is outside bounds
                            let needs_cropping = pan_x < 0.0 || pan_y < 0.0;

                            let final_image = if needs_cropping {
                                let img_width = resized_image.width();
                                let img_height = resized_image.height();

                                let left_crop = if pan_x < 0.0 { (-pan_x) as u32 } else { 0 };
                                let top_crop = if pan_y < 0.0 { (-pan_y) as u32 } else { 0 };

                                let safe_left_crop = left_crop.min(img_width);
                                let safe_top_crop = top_crop.min(img_height);

                                let crop_width = img_width.saturating_sub(safe_left_crop);
                                let crop_height = img_height.saturating_sub(safe_top_crop);

                                if crop_width > 0 && crop_height > 0 {
                                    let cropped = image::imageops::crop_imm(
                                        &resized_image,
                                        safe_left_crop,
                                        safe_top_crop,
                                        crop_width,
                                        crop_height,
                                    )
                                    .to_image();
                                    image::DynamicImage::ImageRgba8(cropped)
                                } else {
                                    resized_image
                                }
                            } else {
                                resized_image
                            };

                            // Create protocol with processed image
                            let protocol = self.picker.new_resize_protocol(final_image);
                            self.resource_protocols.insert(viewport_key.clone(), protocol);
                        }

                        // Calculate screen position
                        let screen_x = canvas_area.x as f64 + (placement.canvas_x - vp_x) * vp_zoom;
                        let screen_y = canvas_area.y as f64 + (placement.canvas_y - vp_y) * vp_zoom;

                        // Adjust for cropping offset
                        let pan_x = (placement.canvas_x - vp_x) * vp_zoom;
                        let pan_y = (placement.canvas_y - vp_y) * vp_zoom;

                        let final_x = if pan_x < 0.0 {
                            canvas_area.x as f64
                        } else {
                            screen_x
                        };

                        let final_y = if pan_y < 0.0 {
                            canvas_area.y as f64
                        } else {
                            screen_y
                        };

                        let final_rect = ratatui::layout::Rect::new(
                            final_x.max(0.0) as u16,
                            final_y.max(0.0) as u16,
                            canvas_area.width,
                            canvas_area.height,
                        );

                        // Render with the viewport-specific protocol
                        let image_widget = ratatui_image::StatefulImage::default();
                        if let Some(protocol) = self.resource_protocols.get_mut(&viewport_key) {
                            f.render_stateful_widget(image_widget, final_rect, protocol);
                        }
                    }
                }
            }
        }

        // Fuzzy finder overlay
        if matches!(self.mode, Mode::FuzzyFinder) {
            let overlay_area = ratatui::layout::Rect::new(
                size.width / 4,
                size.height / 4,
                size.width / 2,
                size.height / 2,
            );
            let overlay_block = ratatui::widgets::Block::default()
                .title("Fuzzy File Finder")
                .borders(ratatui::widgets::Borders::ALL)
                .border_style(Style::default().fg(Color::White));
            f.render_widget(&overlay_block, overlay_area);

            let inner_area = overlay_block.inner(overlay_area);
            let overlay_layout = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(1), // Query input
                    Constraint::Min(1),    // Results list
                ])
                .split(inner_area);

            // Query input
            let query_text = format!("> {}", self.fuzzy_query);
            let query_paragraph = Paragraph::new(query_text)
                .style(Style::default().fg(Color::White).bg(Color::Black));
            f.render_widget(query_paragraph, overlay_layout[0]);

            // Results list
            let results: Vec<Line> = self
                .fuzzy_matches
                .iter()
                .enumerate()
                .take(10)
                .map(|(i, (file, _))| {
                    let style = if i == self.fuzzy_selected {
                        Style::default().fg(Color::Black).bg(Color::White)
                    } else {
                        Style::default().fg(Color::White)
                    };
                    Line::from(Span::styled(file.clone(), style))
                })
                .collect();
            let results_paragraph =
                Paragraph::new(Text::from(results)).wrap(ratatui::widgets::Wrap { trim: true });
            f.render_widget(results_paragraph, overlay_layout[1]);
        }

        // Info line (buffer info and viewport info)
        let buffer_info = if let Some(buffer) = self.current_buffer() {
            format!(
                "Buffer: {} ({}/{})",
                buffer.name(),
                self.current_buffer_index + 1,
                self.buffers.len()
            )
        } else {
            "No buffers".to_string()
        };

        let viewport_info = if let Some(buffer) = self.current_buffer() {
            if let Some(viewport) = buffer.viewport() {
                format!(
                    " | Zoom: {:.2}x | Pos: ({:.0}, {:.0})",
                    viewport.zoom, viewport.x, viewport.y
                )
            } else {
                "".to_string()
            }
        } else {
            "".to_string()
        };

        let info_line = Line::from(vec![
            Span::styled(buffer_info, Style::default().fg(Color::White)),
            Span::styled(viewport_info, Style::default().fg(Color::Cyan)),
        ]);

        let info = Paragraph::new(Text::from(info_line))
            .style(Style::default().bg(self.theme.ui_bg).fg(self.theme.ui_fg));
        f.render_widget(info, chunks[1]);

        let mut chunk_index = 2;

        // Completion line (shown when there are completion candidates)
        if show_completion {
            let completion_text = if let Some(index) = self.completion_index {
                // Show all candidates with current one highlighted
                let mut spans = Vec::new();
                for (i, candidate) in self.completion_candidates.iter().enumerate() {
                    if i > 0 {
                        spans.push(Span::styled(" ", Style::default().fg(self.theme.ui_fg)));
                    }
                    if i == index {
                        spans.push(Span::styled(
                            candidate,
                            Style::default().fg(Color::Black).bg(Color::White),
                        ));
                    } else {
                        spans.push(Span::styled(
                            candidate,
                            Style::default().fg(self.theme.ui_fg),
                        ));
                    }
                }
                spans
            } else {
                // No current selection, just show all candidates
                let joined = self.completion_candidates.join(" ");
                vec![Span::styled(joined, Style::default().fg(self.theme.ui_fg))]
            };

            let completion_line = Line::from(completion_text);
            let completion = Paragraph::new(Text::from(completion_line))
                .style(Style::default().bg(self.theme.ui_bg).fg(self.theme.ui_fg));
            f.render_widget(completion, chunks[chunk_index]);
            chunk_index += 1;
        }

        // Command line (always visible at bottom)
        let command_text = match &self.mode {
            Mode::Command(cmd) => format!(":{}", cmd),
            Mode::Normal => "NORMAL".to_string(),
            Mode::Visual => "VISUAL".to_string(),
            Mode::Insert => "INSERT".to_string(),
            Mode::Help => "HELP".to_string(),
            Mode::FuzzyFinder => format!("FUZZY: {}", self.fuzzy_query),
        };
        let command_line = Paragraph::new(command_text).style(
            Style::default()
                .fg(self.theme.ui_fg)
                .bg(self.theme.canvas_bg),
        );
        f.render_widget(command_line, chunks[chunk_index]);
    }
}
