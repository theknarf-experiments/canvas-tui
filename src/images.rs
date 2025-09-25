use anyhow::Result;
use std::collections::HashMap;
use base64::{Engine, engine::general_purpose::STANDARD};

/// Image backend trait for different terminal image protocols
pub trait ImageBackend {
    /// Load an image from bytes and return an image ID
    fn load_image(&mut self, data: &[u8], mime_type: &str) -> Result<String>;

    /// Render an image at the given position with size
    fn render_image(&self, image_id: &str, x: u16, y: u16, width: u16, height: u16) -> String;

    /// Check if this backend supports the given MIME type
    fn supports_mime_type(&self, mime_type: &str) -> bool;
}

/// Kitty graphics protocol backend
pub struct KittyBackend {
    next_id: u32,
    loaded_images: HashMap<String, KittyImage>,
}

struct KittyImage {
    id: u32,
    _width: u32,
    _height: u32,
    data: Vec<u8>,
}

impl KittyBackend {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            loaded_images: HashMap::new(),
        }
    }
}

impl ImageBackend for KittyBackend {
    fn load_image(&mut self, data: &[u8], _mime_type: &str) -> Result<String> {
        // For now, just store the data - in a real implementation you'd decode the image
        let id = self.next_id;
        self.next_id += 1;

        let image_id = format!("kitty_{}", id);

        // Simple placeholder - in reality you'd use image crate to get dimensions
        let kitty_image = KittyImage {
            id,
            _width: 100,  // placeholder
            _height: 100, // placeholder
            data: data.to_vec(),
        };

        self.loaded_images.insert(image_id.clone(), kitty_image);
        Ok(image_id)
    }

    fn render_image(&self, image_id: &str, _x: u16, _y: u16, width: u16, height: u16) -> String {
        if let Some(image) = self.loaded_images.get(image_id) {
            // Kitty graphics protocol escape sequence
            // This is a simplified version - real implementation would chunk the data
            format!(
                "\x1b_Gf=32,s={},v={},i={},q=2;{}\x1b\\",
                width, height, image.id,
                STANDARD.encode(&image.data)
            )
        } else {
            String::new()
        }
    }

    fn supports_mime_type(&self, mime_type: &str) -> bool {
        matches!(mime_type, "image/png" | "image/jpeg" | "image/gif" | "image/webp")
    }
}

/// No-op backend for terminals without image support
pub struct NoOpBackend;

impl ImageBackend for NoOpBackend {
    fn load_image(&mut self, _data: &[u8], _mime_type: &str) -> Result<String> {
        Ok("noop".to_string())
    }

    fn render_image(&self, _image_id: &str, _x: u16, _y: u16, _width: u16, _height: u16) -> String {
        String::new()
    }

    fn supports_mime_type(&self, _mime_type: &str) -> bool {
        false
    }
}

/// Detect the best available image backend
pub fn detect_image_backend() -> Box<dyn ImageBackend> {
    // For now, assume Kitty support if we're in a compatible terminal
    // In a real implementation, you'd check environment variables or terminal capabilities
    if std::env::var("TERM").unwrap_or_default().contains("kitty") {
        Box::new(KittyBackend::new())
    } else {
        Box::new(NoOpBackend)
    }
}