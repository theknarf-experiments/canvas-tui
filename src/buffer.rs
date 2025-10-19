use crate::canvas::{CanvasDocument, ImagePlacement, Viewport};
use crate::theme::Theme;
use ratatui::buffer::Buffer as RatatuiBuffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// Represents different types of buffers/views in the application
#[derive(Clone)]
pub enum Buffer {
    /// A document buffer showing a canvas
    Document {
        document: Option<CanvasDocument>,
        viewport: Viewport,
        filepath: Option<std::path::PathBuf>,
    },
    /// An image buffer showing an image
    Image {
        image_data: image::DynamicImage,
        viewport: Viewport,
        filepath: Option<std::path::PathBuf>,
    },
    /// An empty buffer when no document is loaded
    Empty,
}

impl Buffer {
    /// Create a new document buffer
    pub fn new_document(
        document: Option<CanvasDocument>,
        filepath: Option<std::path::PathBuf>,
    ) -> Self {
        Self::Document {
            document,
            viewport: Viewport::default(),
            filepath,
        }
    }

    /// Create a new image buffer
    pub fn new_image(
        image_data: image::DynamicImage,
        filepath: Option<std::path::PathBuf>,
    ) -> Self {
        Self::Image {
            image_data,
            viewport: Viewport::default(),
            filepath,
        }
    }

    /// Create an empty buffer
    pub fn empty() -> Self {
        Self::Empty
    }

    /// Get the display name for this buffer
    pub fn name(&self) -> String {
        match self {
            Buffer::Document { filepath, .. } => filepath
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "[No Name]".to_string()),
            Buffer::Image { filepath, .. } => filepath
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "[Image]".to_string()),
            Buffer::Empty => "[Empty]".to_string(),
        }
    }

    /// Get the filepath for this buffer (if applicable)
    pub fn filepath(&self) -> Option<&std::path::PathBuf> {
        match self {
            Buffer::Document { filepath, .. } => filepath.as_ref(),
            Buffer::Image { filepath, .. } => filepath.as_ref(),
            _ => None,
        }
    }

    /// Get the viewport for this buffer (if applicable)
    pub fn viewport(&self) -> Option<&Viewport> {
        match self {
            Buffer::Document { viewport, .. } => Some(viewport),
            Buffer::Image { viewport, .. } => Some(viewport),
            _ => None,
        }
    }

    /// Get mutable viewport for this buffer (if applicable)
    pub fn viewport_mut(&mut self) -> Option<&mut Viewport> {
        match self {
            Buffer::Document { viewport, .. } => Some(viewport),
            Buffer::Image { viewport, .. } => Some(viewport),
            _ => None,
        }
    }

    /// Get the document for this buffer (if applicable)
    pub fn document(&self) -> Option<&CanvasDocument> {
        match self {
            Buffer::Document { document, .. } => document.as_ref(),
            Buffer::Image { .. } => None, // Images don't have documents
            _ => None,
        }
    }

    /// Check if this buffer can be edited (has a document)
    pub fn is_editable(&self) -> bool {
        matches!(self, Buffer::Document { .. })
    }

    /// Get image placements for this buffer (if it has a canvas document)
    pub fn get_image_placements(&self, area: Rect) -> Vec<(ImagePlacement, Rect)> {
        match self {
            Buffer::Document {
                document, viewport, ..
            } => {
                if let Some(doc) = document {
                    let canvas_widget = crate::canvas::CanvasWidget {
                        document: doc,
                        viewport,
                        theme: &Theme::default(), // Theme not needed for placements
                    };
                    let placements = canvas_widget.get_image_placements();

                    // Transform each placement to screen coordinates
                    placements
                        .into_iter()
                        .map(|placement| {
                            // In tldraw, y is the top of the image (Y increases downward)
                            // In canvas space, Y increases upward, so we need to adjust
                            // Use the bottom-left corner as reference since canvas Y increases upward
                            let canvas_bottom_y = placement.canvas_y + placement.canvas_height;

                            let (screen_x, screen_bottom_y) = canvas_widget.canvas_to_screen(
                                placement.canvas_x,
                                canvas_bottom_y,
                                area,
                            );

                            // Calculate screen dimensions based on zoom
                            let screen_width =
                                (placement.canvas_width * viewport.zoom).max(1.0) as u16;
                            let screen_height =
                                (placement.canvas_height * viewport.zoom).max(1.0) as u16;

                            // screen_bottom_y is where the bottom of the image should be
                            // So the top of the image is screen_bottom_y - screen_height
                            let screen_y = screen_bottom_y - screen_height as i16;

                            let screen_rect = Rect::new(
                                screen_x.max(0) as u16,
                                screen_y.max(0) as u16,
                                screen_width,
                                screen_height,
                            );

                            (placement, screen_rect)
                        })
                        .collect()
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    /// Render this buffer to the given area
    pub fn render(
        &self,
        area: Rect,
        buf: &mut RatatuiBuffer,
        theme: &Theme,
        _commands: &crate::commands::CommandRegistry,
        _keymap: &crate::app::KeyMap,
    ) {
        match self {
            Buffer::Document {
                document, viewport, ..
            } => {
                if let Some(doc) = document {
                    let canvas_widget = crate::canvas::CanvasWidget {
                        document: doc,
                        viewport: viewport,
                        theme,
                    };
                    canvas_widget.render(area, buf);
                } else {
                    // Render empty document message
                    use ratatui::widgets::{Block, Borders, Paragraph};
                    let empty = Paragraph::new(
                        "No document loaded. Press :e <file> to load OCIF or Tldraw files.",
                    )
                    .block(Block::default().borders(Borders::ALL).title("Canvas"));
                    empty.render(area, buf);
                }
            }
            Buffer::Image { .. } => {
                // Image rendering is handled in the app's UI method with stateful widgets
                // This case should not be reached, but provide a fallback
                use ratatui::widgets::{Block, Borders, Paragraph};
                let placeholder = Paragraph::new("Image loaded - rendering via ratatui-image")
                    .block(Block::default().borders(Borders::ALL).title("Image"));
                placeholder.render(area, buf);
            }
            Buffer::Empty => {
                use ratatui::widgets::{Block, Borders, Paragraph};
                let empty = Paragraph::new(
                    "Welcome to OCWG-TUI\n\nUse :e <file> to load a document\nUse :h for help",
                )
                .block(Block::default().borders(Borders::ALL).title("Welcome"));
                empty.render(area, buf);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_buffer_names() {
        let empty = Buffer::empty();
        assert_eq!(empty.name(), "[Empty]");

        // Test help buffer (created dynamically now)
        let help = Buffer::new_document(
            Some(crate::canvas::CanvasDocument::Text("test".to_string())),
            Some(std::path::PathBuf::from("[Help]")),
        );
        assert_eq!(help.name(), "[Help]");

        let doc_with_name = Buffer::new_document(None, Some(std::path::PathBuf::from("test.tldr")));
        assert_eq!(doc_with_name.name(), "test.tldr");

        let doc_without_name = Buffer::new_document(None, None);
        assert_eq!(doc_without_name.name(), "[No Name]");
    }

    #[test]
    fn test_buffer_viewport_access() {
        let mut empty = Buffer::empty();
        assert!(empty.viewport().is_none());
        assert!(empty.viewport_mut().is_none());

        // Help buffers are now document buffers with text content
        let mut help = Buffer::new_document(
            Some(crate::canvas::CanvasDocument::Text("help".to_string())),
            None,
        );
        assert!(help.viewport().is_some());
        assert!(help.viewport_mut().is_some());

        let mut doc = Buffer::new_document(None, None);
        assert!(doc.viewport().is_some());
        assert!(doc.viewport_mut().is_some());

        // Test viewport modification
        if let Some(viewport) = doc.viewport_mut() {
            viewport.x = 100.0;
            viewport.y = 200.0;
            viewport.zoom = 2.0;
        }

        if let Some(viewport) = doc.viewport() {
            assert_eq!(viewport.x, 100.0);
            assert_eq!(viewport.y, 200.0);
            assert_eq!(viewport.zoom, 2.0);
        }
    }

    #[test]
    fn test_buffer_document_access() {
        let empty = Buffer::empty();
        assert!(empty.document().is_none());

        // Help buffers now have text documents
        let help = Buffer::new_document(
            Some(crate::canvas::CanvasDocument::Text("help".to_string())),
            None,
        );
        assert!(help.document().is_some());

        let doc = Buffer::new_document(None, None);
        assert!(doc.document().is_none());

        // Test that we can access the text document
        if let Some(canvas_doc) = help.document() {
            match canvas_doc {
                crate::canvas::CanvasDocument::Text(text) => assert_eq!(text, "help"),
                _ => panic!("Expected Text document"),
            }
        }
    }

    #[test]
    fn test_buffer_is_editable() {
        let empty = Buffer::empty();
        assert!(!empty.is_editable());

        let doc = Buffer::new_document(None, None);
        assert!(doc.is_editable());
    }
}
