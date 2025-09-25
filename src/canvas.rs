use crate::images::ImageBackend;
use crate::ocif::{Node, OcifDocument, Resource};
use crate::theme::Theme;
use crate::tldraw::TldrawSnapshot;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;
use std::collections::HashMap;

/// Canvas widget that renders infinite canvas content
pub struct CanvasWidget<'a> {
    pub document: CanvasDocument,
    pub viewport: Viewport,
    pub image_backend: &'a mut dyn ImageBackend,
    pub theme: &'a Theme,
}

#[derive(Clone)]
pub struct Viewport {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
    pub width: u16,
    pub height: u16,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
            width: 80,
            height: 24,
        }
    }
}

#[derive(Clone)]
pub enum CanvasDocument {
    Ocif(OcifDocument),
    Tldraw(TldrawSnapshot),
    Text(String),
}

impl CanvasDocument {
    /// Create a new empty text document
    pub fn new() -> Self {
        Self::Text(String::new())
    }

    pub fn load_ocif(json: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let doc = OcifDocument::from_json(json)?;
        Ok(Self::Ocif(doc))
    }

    pub fn load_tldraw(json: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let snapshot = TldrawSnapshot::from_json_flexible(json)?;
        Ok(Self::Tldraw(snapshot))
    }

    pub fn get_shapes(&self) -> Vec<CanvasShape> {
        match self {
            CanvasDocument::Ocif(doc) => doc.nodes.as_ref()
                .unwrap_or(&vec![])
                .iter()
                .map(|node| CanvasShape::from_ocif_node(node))
                .collect(),
            CanvasDocument::Tldraw(snapshot) => snapshot.shapes()
                .iter()
                .filter_map(|record| CanvasShape::from_tldraw_record(record))
                .collect(),
            CanvasDocument::Text(text) => {
                // Create a text shape for the help content
                vec![CanvasShape {
                    id: "help-text".to_string(),
                    x: 10.0,
                    y: 10.0,
                    width: 800.0, // Wide enough for text
                    height: 600.0, // Tall enough for text
                    shape_type: ShapeType::Text(text.clone()),
                    resource_id: None,
                    style: ShapeStyle::default(),
                }]
            }
        }
    }

    pub fn get_resources(&self) -> HashMap<String, Resource> {
        match self {
            CanvasDocument::Ocif(doc) => {
                let mut resources = HashMap::new();
                if let Some(res_list) = &doc.resources {
                    for res in res_list {
                        resources.insert(res.id.clone(), res.clone());
                    }
                }
                resources
            }
            CanvasDocument::Tldraw(_) => HashMap::new(), // Tldraw resources are embedded in records
            CanvasDocument::Text(_) => HashMap::new(), // Text documents have no resources
        }
    }

    pub fn get_bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let shapes = self.get_shapes();
        if shapes.is_empty() {
            return None;
        }

        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;

        for shape in shapes {
            match &shape.shape_type {
                ShapeType::Draw(segments) => {
                    // For draw shapes, calculate bounds from segments
                    for segment in segments {
                        for &(px, py) in segment {
                            let abs_x = shape.x + px;
                            let abs_y = shape.y + py;
                            min_x = min_x.min(abs_x);
                            min_y = min_y.min(abs_y);
                            max_x = max_x.max(abs_x);
                            max_y = max_y.max(abs_y);
                        }
                    }
                }
                _ => {
                    // For other shapes, use position + size
                    min_x = min_x.min(shape.x);
                    min_y = min_y.min(shape.y);
                    max_x = max_x.max(shape.x + shape.width);
                    max_y = max_y.max(shape.y + shape.height);
                }
            }
        }

        Some((min_x, min_y, max_x, max_y))
    }

    /// Save the document to a JSON string
    pub fn to_json(&self) -> Result<String, Box<dyn std::error::Error>> {
        match self {
            CanvasDocument::Ocif(doc) => {
                Ok(doc.to_json()?)
            }
            CanvasDocument::Tldraw(snapshot) => {
                Ok(snapshot.to_json()?)
            }
            CanvasDocument::Text(text) => {
                // For text documents, just return the text as JSON
                Ok(format!("{{\"text\": {}}}", serde_json::to_string(text)?))
            }
        }
    }

    /// Get the file extension that should be used for this document type
    pub fn file_extension(&self) -> &'static str {
        match self {
            CanvasDocument::Ocif(_) => "ocif.json",
            CanvasDocument::Tldraw(_) => "tldraw",
            CanvasDocument::Text(_) => "txt",
        }
    }
}

#[derive(Clone, Debug)]
pub struct CanvasShape {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub shape_type: ShapeType,
    pub resource_id: Option<String>,
    pub style: ShapeStyle,
}

#[derive(Clone, Debug)]
pub enum ShapeType {
    Rectangle,
    Oval,
    Arrow { start: (f64, f64), end: (f64, f64) },
    Text(String),
    Image,
    Draw(Vec<Vec<(f64, f64)>>), // Vec of segments, each segment is a vec of (x,y) points
    Unknown,
}

#[derive(Clone, Debug)]
pub struct ShapeStyle {
    pub stroke_color_name: Option<String>,
    pub fill_color_name: Option<String>,
    pub stroke_width: f64,
}

impl Default for ShapeStyle {
    fn default() -> Self {
        Self {
            stroke_color_name: Some("black".to_string()),
            fill_color_name: None,
            stroke_width: 1.0,
        }
    }
}

impl ShapeStyle {
    /// Get the stroke color using the current theme
    pub fn stroke_color(&self, theme: &Theme) -> Option<Color> {
        self.stroke_color_name.as_ref()
            .and_then(|name| parse_color(name, theme))
    }

    /// Get the fill color using the current theme
    pub fn fill_color(&self, theme: &Theme) -> Option<Color> {
        self.fill_color_name.as_ref()
            .and_then(|name| parse_color(name, theme))
    }
}

impl CanvasShape {
    fn from_ocif_node(node: &Node) -> Self {
        let (x, y) = node.position.as_ref()
            .and_then(|pos| pos.get(0..2))
            .map(|pos| (pos[0], pos[1]))
            .unwrap_or((0.0, 0.0));

        let (width, height) = node.size.as_ref()
            .and_then(|size| size.get(0..2))
            .map(|size| (size[0], size[1]))
            .unwrap_or((100.0, 100.0));

        let shape_type = if let Some(data) = &node.data {
            if let Some(ext) = data.first() {
                match ext.type_.as_str() {
                    "@ocif/node/rect" => ShapeType::Rectangle,
                    "@ocif/node/oval" => ShapeType::Oval,
                    "@ocif/node/text" => {
                        let text = ext.properties.get("text")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        ShapeType::Text(text.to_string())
                    }
                    "@ocif/node/arrow" => {
                        // Extract arrow start/end from extension
                        let start = ext.properties.get("start")
                            .and_then(|v| v.as_array())
                            .and_then(|arr| arr.get(0..2))
                            .map(|arr| (arr[0].as_f64().unwrap_or(0.0), arr[1].as_f64().unwrap_or(0.0)))
                            .unwrap_or((0.0, 0.0));
                        let end = ext.properties.get("end")
                            .and_then(|v| v.as_array())
                            .and_then(|arr| arr.get(0..2))
                            .map(|arr| (arr[0].as_f64().unwrap_or(0.0), arr[1].as_f64().unwrap_or(0.0)))
                            .unwrap_or((0.0, 0.0));
                        ShapeType::Arrow { start, end }
                    }
                    _ => ShapeType::Unknown,
                }
            } else {
                ShapeType::Unknown
            }
        } else {
            ShapeType::Unknown
        };

        let mut style = ShapeStyle::default();
        if let Some(data) = &node.data {
            if let Some(ext) = data.first() {
                if let Some(color) = ext.properties.get("strokeColor").and_then(|v| v.as_str()) {
                    style.stroke_color_name = Some(color.to_string());
                }
                if let Some(color) = ext.properties.get("fillColor").and_then(|v| v.as_str()) {
                    style.fill_color_name = Some(color.to_string());
                }
                if let Some(width) = ext.properties.get("strokeWidth").and_then(|v| v.as_f64()) {
                    style.stroke_width = width;
                }
            }
        }

        Self {
            id: node.id.clone(),
            x,
            y,
            width,
            height,
            shape_type,
            resource_id: node.resource.clone(),
            style,
        }
    }

    fn from_tldraw_record(record: &crate::tldraw::TLRecord) -> Option<Self> {
        if record.effective_type_name() != "shape" {
            return None;
        }



        let x = record.properties.get("x")?.as_f64().unwrap_or(0.0);
        let y = record.properties.get("y")?.as_f64().unwrap_or(0.0);
        let props = match record.properties.get("props") {
            Some(val) => match val.as_object() {
                Some(obj) => obj,
                None => return None,
            },
            None => {
                return None;
            }
        };

        let (width, height) = if let Some(size_obj) = props.get("size").and_then(|v| v.as_object()) {
            // Draw shapes have size in props.size
            let w = match size_obj.get("w") {
                Some(val) => val.as_f64().unwrap_or(100.0),
                None => {
                    100.0
                }
            };
            let h = match size_obj.get("h") {
                Some(val) => val.as_f64().unwrap_or(100.0),
                None => {
                    100.0
                }
            };
            (w, h)
        } else {
            // Other shapes have w/h directly in props
            let w = match props.get("w") {
                Some(val) => val.as_f64().unwrap_or(100.0),
                None => {
                    100.0
                }
            };
            let h = match props.get("h") {
                Some(val) => val.as_f64().unwrap_or(100.0),
                None => {
                    100.0
                }
            };
            (w, h)
        };

        let shape_type_str = record.type_.as_deref().unwrap_or("");
        if record.type_.as_deref() == Some("draw") {
        }

        let shape_type = match shape_type_str {
            "draw" => {
                // Parse draw segments
                let segments = match props.get("segments") {
                    Some(segments_val) => {
                        match segments_val.as_array() {
                            Some(segments_array) => {
                                let parsed_segments: Vec<Vec<(f64, f64)>> = segments_array.iter()
                                    .filter_map(|segment| {
                                        segment.get("points")?.as_array().map(|points_array| {
                                            points_array.iter()
                                                .filter_map(|point| {
                                                    if let Some(obj) = point.as_object() {
                                                        let x = obj.get("x")?.as_f64().unwrap_or(0.0);
                                                        let y = obj.get("y")?.as_f64().unwrap_or(0.0);
                                                        Some((x, y))
                                                    } else {
                                                        None
                                                    }
                                                })
                                                .collect::<Vec<(f64, f64)>>()
                                        })
                                    })
                                    .collect();
                                parsed_segments
                            }
                            None => {
                                vec![]
                            }
                        }
                    }
                    None => {
                        vec![]
                    }
                };
                ShapeType::Draw(segments)
            }
            "geo" => {
                match props.get("geo")?.as_str()? {
                    "rectangle" => ShapeType::Rectangle,
                    "ellipse" => ShapeType::Oval,
                    _ => ShapeType::Rectangle,
                }
            }
            "text" => {
                // Try simple text first, then richText
                let text = if let Some(simple_text) = props.get("text").and_then(|v| v.as_str()) {
                    simple_text.to_string()
                } else if let Some(rich_text) = props.get("richText") {
                    // Extract text from richText structure
                    extract_text_from_rich_text(rich_text)
                } else {
                    "".to_string()
                };
                ShapeType::Text(text)
            }
            "image" => ShapeType::Image,
            "arrow" => {
                // Tldraw arrows have start and end points
                let start = (0.0, 0.0); // placeholder
                let end = (width, height); // placeholder
                ShapeType::Arrow { start, end }
            }
            _ => ShapeType::Unknown,
        };

        let mut style = ShapeStyle::default();
        if let Some(color_str) = props.get("color").and_then(|v| v.as_str()) {
            style.stroke_color_name = Some(color_str.to_string());
        }
        if let Some(fill_str) = props.get("fill").and_then(|v| v.as_str()) {
            if fill_str != "none" {
                style.fill_color_name = Some(fill_str.to_string());
            }
        }

        let shape = Self {
            id: record.id.clone(),
            x,
            y,
            width,
            height,
            shape_type,
            resource_id: None, // Tldraw embeds resources differently
            style,
        };

        if record.type_.as_deref() == Some("draw") {
        }

        Some(shape)
    }
}

fn extract_text_from_rich_text(rich_text: &serde_json::Value) -> String {
    let mut text = String::new();

    if let Some(content) = rich_text.get("content").and_then(|c| c.as_array()) {
        for item in content {
            if let Some(item_type) = item.get("type").and_then(|t| t.as_str()) {
                match item_type {
                    "paragraph" => {
                        if let Some(para_content) = item.get("content").and_then(|c| c.as_array()) {
                            for para_item in para_content {
                                if let Some(text_content) = para_item.get("text").and_then(|t| t.as_str()) {
                                    text.push_str(text_content);
                                }
                            }
                        }
                        text.push('\n'); // Add newline after paragraph
                    }
                    _ => {} // Handle other types if needed
                }
            }
        }
    }

    text.trim().to_string()
}

fn parse_color(color_str: &str, theme: &Theme) -> Option<Color> {
    // First try theme-specific color mapping
    if let Some(color) = theme.get_shape_color(color_str) {
        return Some(color);
    }

    // Fallback to basic color parsing for hex colors or unknown names
    if color_str.starts_with('#') && color_str.len() == 7 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&color_str[1..3], 16),
            u8::from_str_radix(&color_str[3..5], 16),
            u8::from_str_radix(&color_str[5..7], 16),
        ) {
            return Some(Color::Rgb(r, g, b));
        }
    }

    // For unknown color names, return the theme's default stroke color
    Some(theme.default_stroke)
}

impl<'a> Widget for CanvasWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Clear the area with theme background
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                buf.cell_mut((x as u16, y as u16)).unwrap()
                    .set_char(' ')
                    .set_bg(self.theme.canvas_bg);
            }
        }

        // Render shapes
        for shape in self.document.get_shapes() {
            self.render_shape(&shape, area, buf);
        }
    }
}

impl<'a> CanvasWidget<'a> {
    fn render_shape(&self, shape: &CanvasShape, area: Rect, buf: &mut Buffer) {
        // Convert canvas coordinates to screen coordinates
        let screen_x = ((shape.x - self.viewport.x) * self.viewport.zoom) as i16 + area.left() as i16;
        let screen_y = ((shape.y - self.viewport.y) * self.viewport.zoom) as i16 + area.top() as i16;
        let screen_width = (shape.width * self.viewport.zoom) as u16;
        let screen_height = (shape.height * self.viewport.zoom) as u16;

        // Skip if completely outside viewport
        // For draw shapes, be more lenient since they can extend far beyond nominal bounds
        let skip_shape = match &shape.shape_type {
            ShapeType::Draw(_) => {
                // For draw shapes, only skip if way outside viewport (500 pixel margin)
                screen_x + 500 <= area.left() as i16 ||
                screen_x - 500 >= area.right() as i16 ||
                screen_y + 500 <= area.top() as i16 ||
                screen_y - 500 >= area.bottom() as i16
            }
            _ => {
                // For other shapes, use normal bounds check
                screen_x + screen_width as i16 <= area.left() as i16 ||
                screen_x >= area.right() as i16 ||
                screen_y + screen_height as i16 <= area.top() as i16 ||
                screen_y >= area.bottom() as i16
            }
        };

        if skip_shape {
            return;
        }

        match &shape.shape_type {
            ShapeType::Rectangle => {
                self.render_rectangle(screen_x, screen_y, screen_width, screen_height, &shape.style, self.theme, buf);
            }
            ShapeType::Oval => {
                self.render_oval(screen_x, screen_y, screen_width, screen_height, &shape.style, self.theme, buf);
            }
            ShapeType::Text(text) => {
                self.render_text(screen_x, screen_y, text, self.theme, buf);
            }
            ShapeType::Image => {
                if let Some(resource_id) = &shape.resource_id {
                    self.render_image_placeholder(screen_x, screen_y, screen_width, screen_height, resource_id, self.theme, buf);
                }
            }
            ShapeType::Arrow { start, end } => {
                self.render_arrow(*start, *end, &shape.style, self.theme, buf);
            }
            ShapeType::Draw(segments) => {
                self.render_draw(segments, shape.x, shape.y, &shape.style, self.theme, buf);
            }
            ShapeType::Unknown => {
                // Render as a simple box
                self.render_rectangle(screen_x, screen_y, screen_width, screen_height, &ShapeStyle::default(), self.theme, buf);
            }
        }
    }

    fn render_rectangle(&self, x: i16, y: i16, width: u16, height: u16, style: &ShapeStyle, theme: &Theme, buf: &mut Buffer) {
        let start_x = x.max(0) as u16;
        let start_y = y.max(0) as u16;
        let end_x = (x + width as i16).min(buf.area.width as i16) as u16;
        let end_y = (y + height as i16).min(buf.area.height as i16) as u16;

        let stroke_color = style.stroke_color(theme).unwrap_or(theme.default_stroke);

        // Draw border
        for dx in start_x..end_x {
            if dx >= start_x && dx < end_x {
                // Top and bottom
                if start_y < end_y {
                    buf.cell_mut((dx, start_y)).unwrap().set_char('─').set_style(Style::default().fg(stroke_color));
                    if end_y > start_y + 1 {
                        buf.cell_mut((dx, end_y - 1)).unwrap().set_char('─').set_style(Style::default().fg(stroke_color));
                    }
                }
            }
        }

        for dy in start_y..end_y {
            if dy >= start_y && dy < end_y {
                // Left and right
                if start_x < end_x {
                    buf.cell_mut((start_x, dy)).unwrap().set_char('│').set_style(Style::default().fg(stroke_color));
                    if end_x > start_x + 1 {
                        buf.cell_mut((end_x - 1, dy)).unwrap().set_char('│').set_style(Style::default().fg(stroke_color));
                    }
                }
            }
        }

        // Corners
        if start_x < end_x && start_y < end_y {
            buf.cell_mut((start_x, start_y)).unwrap().set_char('┌').set_style(Style::default().fg(stroke_color));
            buf.cell_mut((end_x - 1, start_y)).unwrap().set_char('┐').set_style(Style::default().fg(stroke_color));
            buf.cell_mut((start_x, end_y - 1)).unwrap().set_char('└').set_style(Style::default().fg(stroke_color));
            buf.cell_mut((end_x - 1, end_y - 1)).unwrap().set_char('┘').set_style(Style::default().fg(stroke_color));
        }
    }

    fn render_oval(&self, x: i16, y: i16, width: u16, height: u16, style: &ShapeStyle, theme: &Theme, buf: &mut Buffer) {
        // Simple oval approximation using characters
        let radius_x = width as f64 / 2.0;
        let radius_y = height as f64 / 2.0;
        let fill_color = style.fill_color(theme).unwrap_or(theme.default_stroke);

        for dy in 0..height as i16 {
            for dx in 0..width as i16 {
                let px = x + dx;
                let py = y + dy;
                if px >= 0 && px < buf.area.width as i16 && py >= 0 && py < buf.area.height as i16 {
                    let rel_x = dx as f64 - radius_x;
                    let rel_y = dy as f64 - radius_y;
                    if (rel_x * rel_x) / (radius_x * radius_x) + (rel_y * rel_y) / (radius_y * radius_y) <= 1.0 {
                        buf.cell_mut((px as u16, py as u16)).unwrap().set_char('█').set_style(Style::default().fg(fill_color));
                    }
                }
            }
        }
    }

    fn render_text(&self, x: i16, y: i16, text: &str, theme: &Theme, buf: &mut Buffer) {
        let lines: Vec<&str> = text.split('\n').collect();
        for (i, line) in lines.iter().enumerate() {
            let py = y + i as i16;
            if py >= 0 && py < buf.area.height as i16 {
                for (j, ch) in line.chars().enumerate() {
                    let px = x + j as i16;
                    if px >= 0 && px < buf.area.width as i16 {
                        buf.cell_mut((px as u16, py as u16)).unwrap()
                            .set_char(ch)
                            .set_fg(theme.ui_fg);
                    }
                }
            }
        }
    }

    fn render_image_placeholder(&self, x: i16, y: i16, width: u16, height: u16, resource_id: &str, theme: &Theme, buf: &mut Buffer) {
        // Render a placeholder box with the resource ID
        let text = format!("[IMG:{}]", resource_id);
        self.render_text(x, y, &text, theme, buf);

        // Draw a simple border
        self.render_rectangle(x - 1, y - 1, width + 2, height + 2, &ShapeStyle::default(), theme, buf);
    }

    fn render_draw(&self, segments: &Vec<Vec<(f64, f64)>>, shape_x: f64, shape_y: f64, style: &ShapeStyle, theme: &Theme, buf: &mut Buffer) {
        let stroke_color = style.stroke_color(theme).unwrap_or(theme.default_stroke);

        for segment in segments {
            if segment.len() < 2 {
                continue;
            }

            // Draw lines between consecutive points in the segment
            for i in 0..segment.len() - 1 {
                let start = (shape_x + segment[i].0, shape_y + segment[i].1);
                let end = (shape_x + segment[i + 1].0, shape_y + segment[i + 1].1);

                let start_x = ((start.0 - self.viewport.x) * self.viewport.zoom) as i16;
                let start_y = ((start.1 - self.viewport.y) * self.viewport.zoom) as i16;
                let end_x = ((end.0 - self.viewport.x) * self.viewport.zoom) as i16;
                let end_y = ((end.1 - self.viewport.y) * self.viewport.zoom) as i16;

                // Bresenham's line algorithm (simplified)
                let dx = (end_x - start_x).abs();
                let dy = (end_y - start_y).abs();
                let sx = if start_x < end_x { 1 } else { -1 };
                let sy = if start_y < end_y { 1 } else { -1 };
                let mut err = dx - dy;

                let mut x = start_x;
                let mut y = start_y;

                while x >= 0 && x < buf.area.width as i16 && y >= 0 && y < buf.area.height as i16 {
                    buf.cell_mut((x as u16, y as u16)).unwrap().set_char('█').set_style(Style::default().fg(stroke_color));

                    if x == end_x && y == end_y { break; }

                    let e2 = 2 * err;
                    if e2 > -dy {
                        err -= dy;
                        x += sx;
                    }
                    if e2 < dx {
                        err += dx;
                        y += sy;
                    }
                }
            }
        }
    }

    fn render_arrow(&self, start: (f64, f64), end: (f64, f64), style: &ShapeStyle, theme: &Theme, buf: &mut Buffer) {
        // Simple line from start to end
        let start_x = ((start.0 - self.viewport.x) * self.viewport.zoom) as i16;
        let start_y = ((start.1 - self.viewport.y) * self.viewport.zoom) as i16;
        let end_x = ((end.0 - self.viewport.x) * self.viewport.zoom) as i16;
        let end_y = ((end.1 - self.viewport.y) * self.viewport.zoom) as i16;
        let stroke_color = style.stroke_color(theme).unwrap_or(theme.default_stroke);

        // Bresenham's line algorithm (simplified)
        let dx = (end_x - start_x).abs();
        let dy = (end_y - start_y).abs();
        let sx = if start_x < end_x { 1 } else { -1 };
        let sy = if start_y < end_y { 1 } else { -1 };
        let mut err = dx - dy;

        let mut x = start_x;
        let mut y = start_y;

        while x >= 0 && x < buf.area.width as i16 && y >= 0 && y < buf.area.height as i16 {
            buf.cell_mut((x as u16, y as u16)).unwrap().set_char('█').set_style(Style::default().fg(stroke_color));

            if x == end_x && y == end_y { break; }

            let e2 = 2 * err;
            if e2 > -dy {
                err -= dy;
                x += sx;
            }
            if e2 < dx {
                err += dx;
                y += sy;
            }
        }
    }
}