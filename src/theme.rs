use ratatui::style::Color;
use std::collections::HashMap;

/// Represents a color scheme/theme for the TUI
#[derive(Clone, Debug)]
pub struct Theme {
    pub name: String,
    /// Background color for the canvas
    pub canvas_bg: Color,
    /// Background color for UI elements (status bar, etc.)
    pub ui_bg: Color,
    /// Foreground color for UI elements
    pub ui_fg: Color,
    /// Color mappings for shape colors (tldraw color names -> terminal colors)
    pub shape_colors: HashMap<String, Color>,
    /// Default stroke color for shapes
    pub default_stroke: Color,
    /// Default fill color for shapes
    pub default_fill: Option<Color>,
}

impl Theme {
    /// Get the terminal color for a given shape color name
    pub fn get_shape_color(&self, color_name: &str) -> Option<Color> {
        self.shape_colors.get(color_name).cloned()
    }

    /// Dark theme - suitable for terminals with dark backgrounds
    pub fn dark() -> Self {
        let mut shape_colors = HashMap::new();

        // Tldraw color mappings for dark theme
        // These are chosen to be visible on dark backgrounds
        shape_colors.insert("black".to_string(), Color::White);
        shape_colors.insert("white".to_string(), Color::Black);
        shape_colors.insert("red".to_string(), Color::Red);
        shape_colors.insert("orange".to_string(), Color::Rgb(255, 165, 0)); // Orange
        shape_colors.insert("yellow".to_string(), Color::Yellow);
        shape_colors.insert("green".to_string(), Color::Green);
        shape_colors.insert("blue".to_string(), Color::Blue);
        shape_colors.insert("indigo".to_string(), Color::Rgb(75, 0, 130)); // Indigo
        shape_colors.insert("violet".to_string(), Color::Magenta);
        shape_colors.insert("grey".to_string(), Color::Gray);
        shape_colors.insert("light-red".to_string(), Color::Rgb(255, 100, 100));
        shape_colors.insert("light-orange".to_string(), Color::Rgb(255, 200, 100));
        shape_colors.insert("light-yellow".to_string(), Color::Rgb(255, 255, 150));
        shape_colors.insert("light-green".to_string(), Color::Rgb(150, 255, 150));
        shape_colors.insert("light-blue".to_string(), Color::Rgb(150, 200, 255));
        shape_colors.insert("light-violet".to_string(), Color::Rgb(200, 150, 255));

        Self {
            name: "dark".to_string(),
            canvas_bg: Color::Black,
            ui_bg: Color::Blue,
            ui_fg: Color::White,
            shape_colors,
            default_stroke: Color::White,
            default_fill: None,
        }
    }

    /// Light theme - suitable for terminals with light backgrounds
    pub fn light() -> Self {
        let mut shape_colors = HashMap::new();

        // Tldraw color mappings for light theme
        // These are chosen to be visible on light backgrounds
        shape_colors.insert("black".to_string(), Color::Black);
        shape_colors.insert("white".to_string(), Color::White);
        shape_colors.insert("red".to_string(), Color::Red);
        shape_colors.insert("orange".to_string(), Color::Rgb(255, 140, 0)); // Dark orange
        shape_colors.insert("yellow".to_string(), Color::Rgb(200, 200, 0)); // Dark yellow
        shape_colors.insert("green".to_string(), Color::Rgb(0, 128, 0)); // Dark green
        shape_colors.insert("blue".to_string(), Color::Blue);
        shape_colors.insert("indigo".to_string(), Color::Rgb(75, 0, 130)); // Indigo
        shape_colors.insert("violet".to_string(), Color::Rgb(128, 0, 128)); // Dark magenta
        shape_colors.insert("grey".to_string(), Color::Gray);
        shape_colors.insert("light-red".to_string(), Color::Rgb(200, 50, 50));
        shape_colors.insert("light-orange".to_string(), Color::Rgb(200, 100, 0));
        shape_colors.insert("light-yellow".to_string(), Color::Rgb(150, 150, 0));
        shape_colors.insert("light-green".to_string(), Color::Rgb(0, 150, 0));
        shape_colors.insert("light-blue".to_string(), Color::Rgb(0, 100, 200));
        shape_colors.insert("light-violet".to_string(), Color::Rgb(150, 0, 150));

        Self {
            name: "light".to_string(),
            canvas_bg: Color::White,
            ui_bg: Color::Rgb(240, 240, 240), // Light gray
            ui_fg: Color::Black,
            shape_colors,
            default_stroke: Color::Black,
            default_fill: None,
        }
    }

    /// Get a theme by name
    pub fn from_name(name: &str) -> Self {
        match name {
            "dark" => Self::dark(),
            "light" => Self::light(),
            _ => Self::dark(), // Default to dark
        }
    }

    /// Get all available theme names
    pub fn available_themes() -> Vec<&'static str> {
        vec!["dark", "light"]
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}
