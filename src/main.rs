use clap::{Parser, Subcommand};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use std::io;
use std::path::PathBuf;

use canvas::app::App;

#[derive(Parser)]
#[command(name = "canvas-tui")]
#[command(about = "Terminal UI for viewing infinite canvas files")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Load an OCIF file
    Ocif {
        /// Path to the OCIF JSON file
        file: PathBuf,
    },
    /// Load a Tldraw file
    Tldraw {
        /// Path to the Tldraw JSON file
        file: PathBuf,
    },
    /// Load an image file
    Image {
        /// Path to the image file
        file: PathBuf,
    },
    /// Test parsing a Tldraw file (debug mode)
    TestTldraw {
        /// Path to the Tldraw JSON file
        file: PathBuf,
    },
    /// Debug shapes in a Tldraw file
    DebugShapes {
        /// Path to the Tldraw JSON file
        file: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app
    let mut app = App::new();

    // Load file if specified
    match cli.command {
        Some(Commands::Ocif { file }) => {
            if let Err(e) = app.load_ocif_file(file) {
                eprintln!("Error loading OCIF file: {}", e);
                return Ok(());
            }
        }
        Some(Commands::Tldraw { file }) => {
            if let Err(e) = app.load_tldraw_file(file) {
                eprintln!("Error loading Tldraw file: {}", e);
                return Ok(());
            }
        }
        Some(Commands::Image { file }) => {
            if let Err(e) = app.load_image_file(file) {
                eprintln!("Error loading image file: {}", e);
                return Ok(());
            }
        }
        Some(Commands::TestTldraw { file }) => {
            use canvas::tldraw::TldrawSnapshot;
            use std::fs;

            let content = fs::read_to_string(&file)?;
            match TldrawSnapshot::from_json_flexible(&content) {
                Ok(_) => println!("Parsed successfully!"),
                Err(e) => eprintln!("Error: {}", e),
            }
            return Ok(());
        }
        Some(Commands::DebugShapes { file }) => {
            use canvas::canvas::CanvasDocument;
            use std::fs;

            let content = fs::read_to_string(&file)?;
            match CanvasDocument::load_tldraw(&content) {
                Ok(document) => {
                    let shapes = document.get_shapes();
                    println!("Found {} shapes:", shapes.len());
                    for shape in shapes {
                        println!(
                            "Shape: {} at ({}, {}) size {}x{}",
                            shape.id, shape.x, shape.y, shape.width, shape.height
                        );
                        match &shape.shape_type {
                            canvas::canvas::ShapeType::Text {
                                content,
                                size,
                                rotation,
                                color,
                            } => {
                                println!(
                                    "  Text: \"{}\" size: {:.1}, rotation: {:.1}°, color: {:?}",
                                    content,
                                    size,
                                    rotation * 180.0 / std::f64::consts::PI,
                                    color
                                );
                            }
                            canvas::canvas::ShapeType::Draw(segments) => {
                                println!("  Draw shape with {} segments", segments.len());
                                for (i, segment) in segments.iter().enumerate() {
                                    println!("    Segment {}: {} points", i, segment.len());
                                    if !segment.is_empty() {
                                        println!(
                                            "      First point: ({}, {})",
                                            segment[0].0, segment[0].1
                                        );
                                        println!(
                                            "      Last point: ({}, {})",
                                            segment.last().unwrap().0,
                                            segment.last().unwrap().1
                                        );
                                    }
                                }
                            }
                            other => println!("  Type: {:?}", other),
                        }
                    }
                }
                Err(e) => eprintln!("Error: {}", e),
            }
            return Ok(());
        }
        None => {
            // No file specified, start with empty app
        }
    }

    // Run the app
    let res = app.run(&mut terminal);

    // Restore terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("{:?}", err);
    }

    Ok(())
}
