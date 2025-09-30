use crate::ocif::{Node, OcifDocument, Resource};
use crate::theme::Theme;
use crate::tldraw::TldrawSnapshot;

use ratatui::style::Color;
use ratatui::widgets::Widget;
use ratatui::widgets::canvas::{Canvas, Circle, Context, Line, Rectangle};
use std::collections::HashMap;

use lazy_static::lazy_static;
use rusttype;

/// Flip the Y coordinates of a line to correct upside down characters
fn flip_line_y(line: Line, bottom: f64, height: f64) -> Line {
    Line {
        x1: line.x1,
        y1: bottom + height - (line.y1 - bottom),
        x2: line.x2,
        y2: bottom + height - (line.y2 - bottom),
        color: line.color,
    }
}

// Font data - load from system fonts
lazy_static! {
    static ref FONT: rusttype::Font<'static> = {
        // Try to load common system fonts
        let font_paths = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
            "/System/Library/Fonts/Supplemental/Times New Roman.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ];

        for path in &font_paths {
            if let Ok(data) = std::fs::read(path) {
                if let Some(font) = rusttype::Font::try_from_vec(data) {
                    return font;
                }
            }
        }

        // If no system fonts found, panic with helpful message
        panic!("Failed to load font. Please ensure a TrueType font is available on the system.")
    };
}

/// Simple outline builder for rusttype
struct SimpleOutlineBuilder {
    commands: Vec<OutlineCommand>,
}

#[derive(Clone, Debug)]
enum OutlineCommand {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

impl rusttype::OutlineBuilder for SimpleOutlineBuilder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.commands.push(OutlineCommand::MoveTo(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.commands.push(OutlineCommand::LineTo(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.commands.push(OutlineCommand::QuadTo(x1, y1, x, y));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.commands
            .push(OutlineCommand::CubicTo(x1, y1, x2, y2, x, y));
    }

    fn close(&mut self) {
        self.commands.push(OutlineCommand::Close);
    }
}

/// Fill a character using scanline fill on outline
fn fill_glyph(
    commands: &[OutlineCommand],
    fill_color: Color,
    x: f64,
    y: f64,
    height: f64,
    rotation: f64,
    ctx: &mut Context,
) {
    // Build edges from commands
    let mut edges = Vec::new();
    let mut current_point = (0.0, 0.0);
    let mut start_point = (0.0, 0.0);

    for command in commands {
        match command {
            OutlineCommand::MoveTo(px, py) => {
                current_point = (*px as f64, *py as f64);
                start_point = current_point;
            }
            OutlineCommand::LineTo(px, py) => {
                let end = (*px as f64, *py as f64);
                edges.push((current_point, end));
                current_point = end;
            }
            OutlineCommand::Close => {
                if current_point != start_point {
                    edges.push((current_point, start_point));
                }
                current_point = start_point;
            }
            OutlineCommand::QuadTo(cx, cy, px, py) => {
                // Approximate quadratic with line
                let end = (*px as f64, *py as f64);
                edges.push((current_point, end));
                current_point = end;
            }
            OutlineCommand::CubicTo(c1x, c1y, c2x, c2y, px, py) => {
                // Approximate cubic with line
                let end = (*px as f64, *py as f64);
                edges.push((current_point, end));
                current_point = end;
            }
        }
    }

    // Find bounding box
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (p1, p2) in &edges {
        min_y = min_y.min(p1.1).min(p2.1);
        max_y = max_y.max(p1.1).max(p2.1);
    }

    if edges.is_empty() || min_y >= max_y {
        return;
    }

    let cos_r = rotation.cos();
    let sin_r = rotation.sin();

    // Scanline fill
    let mut y_scan = min_y;
    while y_scan <= max_y {
        let mut intersections = Vec::new();
        for (p1, p2) in &edges {
            if (p1.1 <= y_scan && p2.1 > y_scan) || (p2.1 <= y_scan && p1.1 > y_scan) {
                let t = (y_scan - p1.1) / (p2.1 - p1.1);
                let ix = p1.0 + t * (p2.0 - p1.0);
                intersections.push(ix);
            }
        }
        intersections.sort_by(|a, b| a.partial_cmp(b).unwrap());

        for i in (0..intersections.len()).step_by(2) {
            if i + 1 < intersections.len() {
                let x1 = intersections[i];
                let x2 = intersections[i + 1];
                // Rotate the line endpoints
                let rot_x1 = x1 * cos_r - y_scan * sin_r;
                let rot_y1 = x1 * sin_r + y_scan * cos_r;
                let rot_x2 = x2 * cos_r - y_scan * sin_r;
                let rot_y2 = x2 * sin_r + y_scan * cos_r;
                // Position and flip Y
                let final_x1 = x + rot_x1;
                let final_y1 = y + height - rot_y1;
                let final_x2 = x + rot_x2;
                let final_y2 = y + height - rot_y2;
                let line = Line {
                    x1: final_x1,
                    y1: final_y1,
                    x2: final_x2,
                    y2: final_y2,
                    color: fill_color,
                };
                ctx.draw(&line);
            }
        }
        y_scan += 1.0;
    }
}

/// Draw a character using font outlines
fn draw_character_vector(
    ctx: &mut Context,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    ch: char,
    color: Color,
    fill_color: Option<Color>,
    rotation: f64,
) {
    // Use rusttype to get glyph outline - scale based on consistent font size
    let scale = rusttype::Scale::uniform(height as f32);
    let glyph = FONT.glyph(ch).scaled(scale);

    let mut builder = SimpleOutlineBuilder {
        commands: Vec::new(),
    };
    let has_outline = glyph.build_outline(&mut builder);

    // Fill the glyph if fill_color is provided
    if let Some(fill) = fill_color {
        fill_glyph(&builder.commands, fill, x, y, height, rotation, ctx);
    }

    if has_outline {
        let mut current_x = 0.0;
        let mut current_y = 0.0;
        let mut start_x = 0.0;
        let mut start_y = 0.0;

        for command in &builder.commands {
            match command {
                OutlineCommand::MoveTo(px, py) => {
                    // Apply rotation to the point
                    let rotated_x = *px as f64 * rotation.cos() - *py as f64 * rotation.sin();
                    let rotated_y = *px as f64 * rotation.sin() + *py as f64 * rotation.cos();
                    current_x = rotated_x;
                    current_y = rotated_y;
                    start_x = rotated_x;
                    start_y = rotated_y;
                }
                OutlineCommand::LineTo(px, py) => {
                    // Apply rotation to the point
                    let rotated_x = *px as f64 * rotation.cos() - *py as f64 * rotation.sin();
                    let rotated_y = *px as f64 * rotation.sin() + *py as f64 * rotation.cos();

                    let line = Line {
                        x1: x + current_x,
                        y1: y + current_y,
                        x2: x + rotated_x,
                        y2: y + rotated_y,
                        color,
                    };
                    let flipped_line = flip_line_y(line, y, height);
                    ctx.draw(&flipped_line);
                    current_x = rotated_x;
                    current_y = rotated_y;
                }
                OutlineCommand::QuadTo(_cx, _cy, px, py) => {
                    // Apply rotation to the end point
                    let rotated_x = *px as f64 * rotation.cos() - *py as f64 * rotation.sin();
                    let rotated_y = *px as f64 * rotation.sin() + *py as f64 * rotation.cos();

                    // Approximate quadratic Bézier with line to end point
                    let line = Line {
                        x1: x + current_x,
                        y1: y + current_y,
                        x2: x + rotated_x,
                        y2: y + rotated_y,
                        color,
                    };
                    let flipped_line = flip_line_y(line, y, height);
                    ctx.draw(&flipped_line);
                    current_x = rotated_x;
                    current_y = rotated_y;
                }
                OutlineCommand::CubicTo(_c1x, _c1y, _c2x, _c2y, px, py) => {
                    // Apply rotation to the end point
                    let rotated_x = *px as f64 * rotation.cos() - *py as f64 * rotation.sin();
                    let rotated_y = *px as f64 * rotation.sin() + *py as f64 * rotation.cos();

                    // Approximate cubic Bézier with line to end point
                    let line = Line {
                        x1: x + current_x,
                        y1: y + current_y,
                        x2: x + rotated_x,
                        y2: y + rotated_y,
                        color,
                    };
                    let flipped_line = flip_line_y(line, y, height);
                    ctx.draw(&flipped_line);
                    current_x = rotated_x;
                    current_y = rotated_y;
                }
                OutlineCommand::Close => {
                    if current_x != start_x || current_y != start_y {
                        let line = Line {
                            x1: x + current_x as f64,
                            y1: y + current_y as f64,
                            x2: x + start_x as f64,
                            y2: y + start_y as f64,
                            color,
                        };
                        let flipped_line = flip_line_y(line, y, height);
                        ctx.draw(&flipped_line);
                    }
                }
            }
        }
    } else {
        // Fallback to rectangle if outline not available
        let char_rect = Rectangle {
            x,
            y,
            width,
            height,
            color,
        };
        ctx.draw(&char_rect);
    }
}

/// Canvas widget that renders infinite canvas content
pub struct CanvasWidget<'a> {
    pub document: &'a CanvasDocument,
    pub viewport: &'a Viewport,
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

impl<'a> CanvasWidget<'a> {
    /// Render the canvas to the given area and buffer
    pub fn render(self, area: ratatui::layout::Rect, buf: &mut ratatui::buffer::Buffer) {
        match self.document {
            CanvasDocument::Text(text) => {
                // For text documents, render directly to buffer since Canvas doesn't support text
                self.render_text_document(text, area, buf);
            }
            _ => {
                // For graphic documents, use Canvas widget
                let canvas_width = area.width as f64 / self.viewport.zoom;
                let canvas_height = area.height as f64 / self.viewport.zoom;
                let x_bounds = [self.viewport.x, self.viewport.x + canvas_width];
                let y_bounds = [-self.viewport.y - canvas_height, -self.viewport.y]; // Flip Y bounds to match flipped coordinates

                // Collect shapes before moving self
                let all_shapes = self.document.get_shapes();
                let theme = self.theme;

                let canvas = Canvas::default()
                    .x_bounds(x_bounds)
                    .y_bounds(y_bounds)
                    .paint(move |ctx| {
                        for shape in &all_shapes {
                            Self::draw_shape_static(ctx, shape, theme);
                        }
                    });
                canvas.render(area, buf);
            }
        }
    }

    fn render_text_document(
        &self,
        text: &str,
        area: ratatui::layout::Rect,
        buf: &mut ratatui::buffer::Buffer,
    ) {
        let lines: Vec<&str> = text.split('\n').collect();
        for (i, line) in lines.iter().enumerate() {
            let y = area.top() + i as u16;
            if y >= area.bottom() {
                break;
            }
            for (j, ch) in line.chars().enumerate() {
                let x = area.left() + j as u16;
                if x >= area.right() {
                    break;
                }
                buf.cell_mut((x, y))
                    .unwrap()
                    .set_char(ch)
                    .set_fg(self.theme.ui_fg);
            }
        }
    }

    fn draw_shape_static(
        ctx: &mut ratatui::widgets::canvas::Context,
        shape: &CanvasShape,
        theme: &Theme,
    ) {
        let x = shape.x;
        let y = -shape.y; // Flip Y coordinate to match screen coordinates (Y increases down)
        let width = shape.width;
        let height = shape.height;

        match &shape.shape_type {
            ShapeType::Rectangle => {
                // Draw a rectangle outline
                let rect = Rectangle {
                    x,
                    y,
                    width,
                    height,
                    color: shape
                        .style
                        .stroke_color(theme)
                        .unwrap_or(theme.default_stroke),
                };
                ctx.draw(&rect);
            }
            ShapeType::Oval => {
                // Draw a circle/ellipse approximation
                let radius = (width.min(height) / 2.0) as f64;
                let center_x = x + width / 2.0;
                let center_y = y + height / 2.0;
                let circle = Circle {
                    x: center_x,
                    y: center_y,
                    radius,
                    color: shape
                        .style
                        .stroke_color(theme)
                        .unwrap_or(theme.default_stroke),
                };
                ctx.draw(&circle);
            }
            ShapeType::Text {
                content,
                size,
                rotation,
                color,
            } => {
                // Get text color
                let text_color = if let Some(color_name) = color {
                    parse_color(color_name, theme).unwrap_or(theme.ui_fg)
                } else {
                    shape.style.stroke_color(theme).unwrap_or(theme.ui_fg)
                };

                // Base character dimensions (in canvas units) - increased for visibility
                let char_width = 20.0;
                let scale_factor = size / 16.0; // Assume 16.0 is default size

                // Scaled character dimensions (fallback for spacing)
                let _scaled_char_width = char_width * scale_factor;

                // Rotation is stored in radians from Tldraw, positive is counterclockwise
                let rotation_rad = rotation;

                // Draw each character with proper kerning
                let lines: Vec<&str> = content.split('\n').collect();
                let scale = rusttype::Scale::uniform(*size as f32);

                // Get font vertical metrics for proper baseline alignment
                let v_metrics = FONT.v_metrics(scale);
                let line_height =
                    (v_metrics.ascent - v_metrics.descent + v_metrics.line_gap) as f64;

                for (line_idx, line) in lines.iter().enumerate() {
                    let mut cursor_x = 0.0;
                    // Position baseline for this line (ascent is positive, so we add it to go up from the line origin)
                    let baseline_y = line_idx as f64 * line_height;

                    // Convert line to characters for kerning
                    let chars: Vec<char> = line.chars().collect();

                    for char_idx in 0..chars.len() {
                        let ch = chars[char_idx];

                        // Get glyph metrics for proper spacing
                        let glyph = FONT.glyph(ch).scaled(scale);
                        let h_metrics = glyph.h_metrics();

                        // Position character based on cursor and baseline
                        let char_x = cursor_x;
                        let char_y = baseline_y;

                        // Apply rotation around the text origin
                        let rotated_x = char_x * rotation_rad.cos() - char_y * rotation_rad.sin();
                        let rotated_y = char_x * rotation_rad.sin() + char_y * rotation_rad.cos();

                        // Position relative to shape origin and apply Y flip
                        let final_x = x + rotated_x;
                        let final_y = y - rotated_y; // Flip Y for proper rotation

                         // Draw character if not space
                         if ch != ' ' {
                             // Use consistent dimensions for all characters - bounds are just for reference
                             let glyph_width = *size; // Use font size as width reference
                             let glyph_height = *size; // Use font size as height reference
                             let fill_color_opt = if shape.style.fill_color_name.as_ref().map(|s| s.as_str()) == Some("none") {
                                 None
                             } else {
                                 Some(shape.style.fill_color(theme).unwrap_or(text_color))
                             };
                             draw_character_vector(
                                 ctx,
                                 final_x,
                                 final_y,
                                 glyph_width,
                                 glyph_height,
                                 ch,
                                 text_color,
                                 fill_color_opt,
                                 *rotation_rad,
                             );
                         }

                        // Advance cursor by glyph width (plus kerning if available)
                        cursor_x += h_metrics.advance_width as f64;

                        // Add kerning between this character and the next
                        if char_idx + 1 < chars.len() {
                            let next_ch = chars[char_idx + 1];
                            let kerning = FONT.pair_kerning(scale, ch, next_ch);
                            cursor_x += kerning as f64;
                        }
                    }
                }
            }
            ShapeType::Image => {
                // Draw a placeholder rectangle
                let rect = Rectangle {
                    x,
                    y,
                    width,
                    height,
                    color: theme.default_stroke,
                };
                ctx.draw(&rect);
            }
            ShapeType::Arrow { start, end } => {
                // Draw a line for the arrow
                let line = Line {
                    x1: start.0,
                    y1: -start.1, // Flip Y
                    x2: end.0,
                    y2: -end.1, // Flip Y
                    color: shape
                        .style
                        .stroke_color(theme)
                        .unwrap_or(theme.default_stroke),
                };
                ctx.draw(&line);
            }
            ShapeType::Draw(segments) => {
                // Draw line segments
                for segment in segments {
                    if segment.len() >= 2 {
                        for i in 0..segment.len() - 1 {
                            let p1 = segment[i];
                            let p2 = segment[i + 1];
                            let line = Line {
                                x1: x + p1.0,
                                y1: y - p1.1, // Flip relative Y coordinate
                                x2: x + p2.0,
                                y2: y - p2.1, // Flip relative Y coordinate
                                color: shape
                                    .style
                                    .stroke_color(theme)
                                    .unwrap_or(theme.default_stroke),
                            };
                            ctx.draw(&line);
                        }
                    }
                }
            }
            ShapeType::Unknown => {
                // Draw a simple rectangle
                let rect = Rectangle {
                    x,
                    y,
                    width,
                    height,
                    color: theme.default_stroke,
                };
                ctx.draw(&rect);
            }
        }
    }
}

#[derive(Clone)]
pub enum CanvasDocument {
    Ocif(OcifDocument),
    Tldraw(TldrawSnapshot),
    Text(String),
    Image(String), // Image ID (legacy - not used with ratatui-image)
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
            CanvasDocument::Ocif(doc) => doc
                .nodes
                .as_ref()
                .unwrap_or(&vec![])
                .iter()
                .map(|node| CanvasShape::from_ocif_node(node))
                .collect(),
            CanvasDocument::Tldraw(snapshot) => snapshot
                .shapes()
                .iter()
                .filter_map(|record| CanvasShape::from_tldraw_record(record))
                .collect(),
            CanvasDocument::Text(text) => {
                // Create a text shape for the help content
                vec![CanvasShape {
                    id: "help-text".to_string(),
                    x: 10.0,
                    y: 10.0,
                    width: 800.0,  // Wide enough for text
                    height: 600.0, // Tall enough for text
                    shape_type: ShapeType::Text {
                        content: text.clone(),
                        size: 16.0,
                        rotation: 0.0,
                        color: None,
                    },
                    resource_id: None,
                    style: ShapeStyle::default(),
                }]
            }
            CanvasDocument::Image(_) => {
                // Images don't have shapes, they are rendered directly
                vec![]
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
            CanvasDocument::Text(_) => HashMap::new(),   // Text documents have no resources
            CanvasDocument::Image(_) => HashMap::new(),  // Images have no resources
        }
    }

    pub fn get_bounds(&self) -> Option<(f64, f64, f64, f64)> {
        match self {
            CanvasDocument::Image(_) => {
                // For images, return a default viewport that shows the image at reasonable size
                // This will be overridden by the actual image dimensions when rendering
                Some((0.0, 0.0, 800.0, 600.0))
            }
            _ => {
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
        }
    }

    /// Save the document to a JSON string
    pub fn to_json(&self) -> Result<String, Box<dyn std::error::Error>> {
        match self {
            CanvasDocument::Ocif(doc) => Ok(doc.to_json()?),
            CanvasDocument::Tldraw(snapshot) => Ok(snapshot.to_json()?),
            CanvasDocument::Text(text) => {
                // For text documents, just return the text as JSON
                Ok(format!("{{\"text\": {}}}", serde_json::to_string(text)?))
            }
            CanvasDocument::Image(_) => Err("Cannot save image documents to JSON".into()),
        }
    }

    /// Get the file extension that should be used for this document type
    pub fn file_extension(&self) -> &'static str {
        match self {
            CanvasDocument::Ocif(_) => "ocif.json",
            CanvasDocument::Tldraw(_) => "tldraw",
            CanvasDocument::Text(_) => "txt",
            CanvasDocument::Image(_) => "png", // Default to png, could be detected from path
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
    Arrow {
        start: (f64, f64),
        end: (f64, f64),
    },
    Text {
        content: String,
        size: f64,
        rotation: f64,
        color: Option<String>,
    },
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
        self.stroke_color_name
            .as_ref()
            .and_then(|name| parse_color(name, theme))
    }

    /// Get the fill color using the current theme
    pub fn fill_color(&self, theme: &Theme) -> Option<Color> {
        self.fill_color_name
            .as_ref()
            .and_then(|name| parse_color(name, theme))
    }
}

impl CanvasShape {
    fn from_ocif_node(node: &Node) -> Self {
        let (x, y) = node
            .position
            .as_ref()
            .and_then(|pos| pos.get(0..2))
            .map(|pos| (pos[0], pos[1]))
            .unwrap_or((0.0, 0.0));

        let (width, height) = node
            .size
            .as_ref()
            .and_then(|size| size.get(0..2))
            .map(|size| (size[0], size[1]))
            .unwrap_or((100.0, 100.0));

        let shape_type = if let Some(data) = &node.data {
            if let Some(ext) = data.first() {
                match ext.type_.as_str() {
                    "@ocif/node/rect" => ShapeType::Rectangle,
                    "@ocif/node/oval" => ShapeType::Oval,
                    "@ocif/node/text" => {
                        let text = ext
                            .properties
                            .get("text")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        ShapeType::Text {
                            content: text.to_string(),
                            size: 16.0,
                            rotation: 0.0,
                            color: None,
                        }
                    }
                    "@ocif/node/arrow" => {
                        // Extract arrow start/end from extension
                        let start = ext
                            .properties
                            .get("start")
                            .and_then(|v| v.as_array())
                            .and_then(|arr| arr.get(0..2))
                            .map(|arr| {
                                (
                                    arr[0].as_f64().unwrap_or(0.0),
                                    arr[1].as_f64().unwrap_or(0.0),
                                )
                            })
                            .unwrap_or((0.0, 0.0));
                        let end = ext
                            .properties
                            .get("end")
                            .and_then(|v| v.as_array())
                            .and_then(|arr| arr.get(0..2))
                            .map(|arr| {
                                (
                                    arr[0].as_f64().unwrap_or(0.0),
                                    arr[1].as_f64().unwrap_or(0.0),
                                )
                            })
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
        let rotation = record
            .properties
            .get("rotation")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let props = match record.properties.get("props") {
            Some(val) => match val.as_object() {
                Some(obj) => obj,
                None => return None,
            },
            None => {
                return None;
            }
        };

        let (width, height) = if let Some(size_obj) = props.get("size").and_then(|v| v.as_object())
        {
            // Draw shapes have size in props.size
            let w = match size_obj.get("w") {
                Some(val) => val.as_f64().unwrap_or(100.0),
                None => 100.0,
            };
            let h = match size_obj.get("h") {
                Some(val) => val.as_f64().unwrap_or(100.0),
                None => 100.0,
            };
            (w, h)
        } else {
            // Other shapes have w/h directly in props
            let w = match props.get("w") {
                Some(val) => val.as_f64().unwrap_or(100.0),
                None => 100.0,
            };
            let h = match props.get("h") {
                Some(val) => val.as_f64().unwrap_or(100.0),
                None => 100.0,
            };
            (w, h)
        };

        let shape_type_str = record.type_.as_deref().unwrap_or("");
        if record.type_.as_deref() == Some("draw") {}

        let shape_type = match shape_type_str {
            "draw" => {
                // Parse draw segments
                let segments = match props.get("segments") {
                    Some(segments_val) => match segments_val.as_array() {
                        Some(segments_array) => {
                            let parsed_segments: Vec<Vec<(f64, f64)>> = segments_array
                                .iter()
                                .filter_map(|segment| {
                                    segment.get("points")?.as_array().map(|points_array| {
                                        points_array
                                            .iter()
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
                    },
                    None => {
                        vec![]
                    }
                };
                ShapeType::Draw(segments)
            }
            "geo" => match props.get("geo")?.as_str()? {
                "rectangle" => ShapeType::Rectangle,
                "ellipse" => ShapeType::Oval,
                _ => ShapeType::Rectangle,
            },
            "text" => {
                // Try simple text first, then richText
                let content = if let Some(simple_text) = props.get("text").and_then(|v| v.as_str())
                {
                    simple_text.to_string()
                } else if let Some(rich_text) = props.get("richText") {
                    // Extract text from richText structure
                    extract_text_from_rich_text(rich_text)
                } else {
                    "".to_string()
                };
                // Handle Tldraw text size format: size string + scale factor
                let base_size = match props.get("size").and_then(|v| v.as_str()) {
                    Some("s") => 12.0,  // small
                    Some("m") => 16.0,  // medium
                    Some("l") => 24.0,  // large
                    Some("xl") => 32.0, // extra large
                    _ => 16.0,          // default
                };
                let scale = props.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
                let size = base_size * scale;
                let color = props
                    .get("color")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                ShapeType::Text {
                    content,
                    size,
                    rotation,
                    color,
                }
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

        if record.type_.as_deref() == Some("draw") {}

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
                                if let Some(text_content) =
                                    para_item.get("text").and_then(|t| t.as_str())
                                {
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
