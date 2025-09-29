use crate::app::App;
use std::collections::HashMap;

// Command trait for extensible command system
pub trait AppCommand {
    fn name(&self) -> &'static str;
    fn aliases(&self) -> Vec<&'static str> {
        vec![]
    }
    fn help_text(&self) -> &'static str;
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool>; // Returns a closure that executes the command
}

pub type CommandExecutor = Box<dyn FnOnce(&mut App, &[&str]) -> bool>;

// Concrete command implementations
pub struct QuitCommand;
impl AppCommand for QuitCommand {
    fn name(&self) -> &'static str {
        "q"
    }
    fn aliases(&self) -> Vec<&'static str> {
        vec!["quit"]
    }
    fn help_text(&self) -> &'static str {
        "Exit the application"
    }
    fn execute(&self, _args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        Box::new(|_app| true)
    }
}

pub struct HelpCommand;
impl AppCommand for HelpCommand {
    fn name(&self) -> &'static str {
        "h"
    }
    fn aliases(&self) -> Vec<&'static str> {
        vec!["help"]
    }
    fn help_text(&self) -> &'static str {
        "Show this help"
    }
    fn execute(&self, _args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        Box::new(|app| {
            // Create help content
            let mut help_content = String::from("OCWG-TUI Help\n\n");

            // Add keybindings section
            help_content.push_str("Key Bindings:\n");
            let normal_mappings = app.keymap.mappings_for_mode(&crate::app::Mode::Normal);
            for (key, command) in normal_mappings {
                help_content.push_str(&format!("  {} -> {}\n", key, command.name()));
            }
            help_content.push_str("\n");

            // Add commands section
            help_content.push_str("Commands:\n");
            for (name, cmd) in &app.commands {
                let aliases_str = if cmd.aliases().is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", cmd.aliases().join(", "))
                };
                help_content.push_str(&format!(
                    "  :{}{} - {}\n",
                    name,
                    aliases_str,
                    cmd.help_text()
                ));
            }
            help_content.push_str("\n");

            // Add static help sections
            help_content.push_str("Navigation:\n");
            help_content.push_str("  h/j/k/l or arrow keys  - Pan viewport (left/down/up/right)\n");
            help_content
                .push_str("  +/-                    - Zoom in/out (Shift for fine control)\n");
            help_content.push_str("  c                      - Center viewport on content\n");
            help_content.push_str("  gg                     - Jump to top\n");
            help_content.push_str("  G                      - Jump to bottom\n");
            help_content.push_str("  0                      - Jump to left edge\n");
            help_content.push_str("  $                      - Jump to right edge\n\n");

            help_content.push_str("Modes:\n");
            help_content.push_str("  Normal mode (default)  - Navigation and commands\n");
            help_content.push_str("  Visual mode (v)        - Select shapes\n");
            help_content.push_str("  Insert mode (i)        - Edit text\n");
            help_content.push_str("  Command mode (:)       - Execute commands\n\n");

            help_content.push_str("Buffers:\n");
            help_content.push_str("  Like Vim, you can have multiple buffers open.\n");
            help_content.push_str("  Use :bn and :bp to navigate between them.\n");
            help_content.push_str("  Use :bd to delete the current buffer.\n\n");

            help_content.push_str("File Formats:\n");
            help_content.push_str("  .ocif.json             - Open Canvas Infinite Format\n");
            help_content.push_str("  .tldraw               - Tldraw format\n\n");

            help_content.push_str("Command Mode:\n");
            help_content.push_str("  Enter                  - Execute command\n");
            help_content.push_str("  Esc                    - Cancel command\n");
            help_content.push_str("  Backspace              - Delete character\n");
            help_content.push_str("  ↑/↓                    - Navigate command history\n\n");

            help_content
                .push_str("To return to your document, use :bn to go to the next buffer.\n");

            // Create a new buffer with the help content
            let help_document = crate::canvas::CanvasDocument::Text(help_content);
            let help_buffer = crate::buffer::Buffer::new_document(
                Some(help_document),
                Some(std::path::PathBuf::from("[Help]")),
            );

            // Add it to the buffers list
            app.buffers.push(help_buffer);
            app.current_buffer_index = app.buffers.len() - 1;

            // Center the viewport on the help content
            app.center_viewport_on_content();

            app.status_message =
                "Help opened in new buffer. Use :bn to return to your document.".to_string();
            false
        })
    }
}

pub struct CenterCommand;
impl AppCommand for CenterCommand {
    fn name(&self) -> &'static str {
        "c"
    }
    fn aliases(&self) -> Vec<&'static str> {
        vec!["center"]
    }
    fn help_text(&self) -> &'static str {
        "Center viewport on content"
    }
    fn execute(&self, _args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        Box::new(|app| {
            app.center_viewport_on_content();
            app.status_message = "Viewport centered on content".to_string();
            false
        })
    }
}

pub struct EditCommand;
impl AppCommand for EditCommand {
    fn name(&self) -> &'static str {
        "e"
    }
    fn aliases(&self) -> Vec<&'static str> {
        vec!["edit"]
    }
    fn help_text(&self) -> &'static str {
        "Load a file (OCIF or Tldraw JSON)"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            if args_vec.is_empty() {
                app.status_message = "Usage: :e <filename>. Use :e to edit a file.".to_string();
                return false;
            }

            let filename = args_vec.join(" ");
            let path = std::path::PathBuf::from(&filename);
            if !path.exists() {
                app.status_message = format!("File '{}' not found", filename);
                return false;
            }

            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    match serde_json::from_str::<serde_json::Value>(&content) {
                        Ok(json) => {
                            if json.get("nodes").is_some() {
                                // OCIF
                                match app.load_ocif_file(path) {
                                    Ok(_) => {
                                        app.status_message =
                                            format!("Loaded OCIF file '{}'", filename)
                                    }
                                    Err(e) => {
                                        app.status_message =
                                            format!("Error loading OCIF file: {}", e)
                                    }
                                }
                            } else if json.get("records").is_some()
                                || json.get("store").is_some()
                                || json.get("document").is_some()
                            {
                                // Tldraw
                                match app.load_tldraw_file(path) {
                                    Ok(_) => {
                                        app.status_message =
                                            format!("Loaded Tldraw file '{}'", filename)
                                    }
                                    Err(e) => {
                                        app.status_message =
                                            format!("Error loading Tldraw file: {}", e)
                                    }
                                }
                            } else {
                                app.status_message =
                                    format!("Unknown JSON format in '{}'", filename);
                            }
                        }
                        Err(_) => {
                            app.status_message = format!("File '{}' is not valid JSON", filename);
                        }
                    }
                }
                Err(e) => {
                    app.status_message = format!("Error reading file '{}': {}", filename, e);
                }
            }
            false
        })
    }
}

pub struct ColorschemeCommand;
impl AppCommand for ColorschemeCommand {
    fn name(&self) -> &'static str {
        "colorscheme"
    }
    fn help_text(&self) -> &'static str {
        "Switch color theme (dark, light) or list themes"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            if args_vec.is_empty() {
                let available = crate::theme::Theme::available_themes();
                app.status_message = format!("Available themes: {}", available.join(", "));
            } else {
                let theme_name = &args_vec[0];
                app.theme = crate::theme::Theme::from_name(theme_name);
                app.status_message = format!("Switched to '{}' colorscheme", theme_name);
            }
            false
        })
    }
}

pub struct WriteCommand;
impl AppCommand for WriteCommand {
    fn name(&self) -> &'static str {
        "w"
    }
    fn aliases(&self) -> Vec<&'static str> {
        vec!["write"]
    }
    fn help_text(&self) -> &'static str {
        "Save current document (not implemented)"
    }
    fn execute(&self, _args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        Box::new(|app| {
            app.status_message = "Save not implemented yet".to_string();
            false
        })
    }
}

pub struct BufferNextCommand;
impl AppCommand for BufferNextCommand {
    fn name(&self) -> &'static str {
        "bn"
    }
    fn aliases(&self) -> Vec<&'static str> {
        vec!["bnext"]
    }
    fn help_text(&self) -> &'static str {
        "Go to next buffer"
    }
    fn execute(&self, _args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        Box::new(|app| {
            if app.buffers.len() > 1 {
                app.current_buffer_index = (app.current_buffer_index + 1) % app.buffers.len();
                app.center_viewport_on_content();
                app.status_message = format!("Switched to buffer {}", app.current_buffer_index + 1);
            } else {
                app.status_message = "Only one buffer available".to_string();
            }
            false
        })
    }
}

pub struct BufferPrevCommand;
impl AppCommand for BufferPrevCommand {
    fn name(&self) -> &'static str {
        "bp"
    }
    fn aliases(&self) -> Vec<&'static str> {
        vec!["bprev", "bprevious"]
    }
    fn help_text(&self) -> &'static str {
        "Go to previous buffer"
    }
    fn execute(&self, _args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        Box::new(|app| {
            if app.buffers.len() > 1 {
                app.current_buffer_index = if app.current_buffer_index == 0 {
                    app.buffers.len() - 1
                } else {
                    app.current_buffer_index - 1
                };
                app.center_viewport_on_content();
                app.status_message = format!("Switched to buffer {}", app.current_buffer_index + 1);
            } else {
                app.status_message = "Only one buffer available".to_string();
            }
            false
        })
    }
}

pub struct BufferDeleteCommand;
impl AppCommand for BufferDeleteCommand {
    fn name(&self) -> &'static str {
        "bd"
    }
    fn aliases(&self) -> Vec<&'static str> {
        vec!["bdelete"]
    }
    fn help_text(&self) -> &'static str {
        "Delete current buffer"
    }
    fn execute(&self, _args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        Box::new(|app| {
            if app.current_buffer_index >= app.buffers.len() {
                app.status_message = "Invalid buffer index".to_string();
                return false;
            }

            if app.buffers.len() > 1 {
                let deleted_buffer_name = app.buffers[app.current_buffer_index].name().to_string();
                app.buffers.remove(app.current_buffer_index);

                // Adjust current buffer index
                if app.current_buffer_index >= app.buffers.len() {
                    app.current_buffer_index = app.buffers.len() - 1;
                }

                app.center_viewport_on_content();
                app.status_message = format!("Deleted buffer '{}'", deleted_buffer_name);
            } else {
                // If this is the last buffer, replace it with an empty buffer
                let buffer_name = app.buffers[0].name().to_string();
                app.buffers[0] = crate::buffer::Buffer::empty();
                app.current_buffer_index = 0;
                app.status_message = format!("Cleared buffer '{}'", buffer_name);
            }
            false
        })
    }
}

pub struct MapCommand;
impl AppCommand for MapCommand {
    fn name(&self) -> &'static str {
        "map"
    }
    fn help_text(&self) -> &'static str {
        "List all key mappings or map key to command"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            if args_vec.is_empty() {
                app.show_mappings(None);
            } else {
                let args_slice: Vec<&str> = args_vec.iter().map(|s| s.as_str()).collect();
                app.handle_map_command(&args_slice);
            }
            false
        })
    }
}

pub struct NmapCommand;
impl AppCommand for NmapCommand {
    fn name(&self) -> &'static str {
        "nmap"
    }
    fn help_text(&self) -> &'static str {
        "Map key in normal mode"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            let mut full_args = vec!["n".to_string()];
            full_args.extend(args_vec);
            let args_slice: Vec<&str> = full_args.iter().map(|s| s.as_str()).collect();
            app.handle_map_command(&args_slice);
            false
        })
    }
}

pub struct VmapCommand;
impl AppCommand for VmapCommand {
    fn name(&self) -> &'static str {
        "vmap"
    }
    fn help_text(&self) -> &'static str {
        "Map key in visual mode"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            let mut full_args = vec!["v".to_string()];
            full_args.extend(args_vec);
            let args_slice: Vec<&str> = full_args.iter().map(|s| s.as_str()).collect();
            app.handle_map_command(&args_slice);
            false
        })
    }
}

pub struct ImapCommand;
impl AppCommand for ImapCommand {
    fn name(&self) -> &'static str {
        "imap"
    }
    fn help_text(&self) -> &'static str {
        "Map key in insert mode"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            let mut full_args = vec!["i".to_string()];
            full_args.extend(args_vec);
            let args_slice: Vec<&str> = full_args.iter().map(|s| s.as_str()).collect();
            app.handle_map_command(&args_slice);
            false
        })
    }
}

pub struct CmapCommand;
impl AppCommand for CmapCommand {
    fn name(&self) -> &'static str {
        "cmap"
    }
    fn help_text(&self) -> &'static str {
        "Map key in command mode"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            let mut full_args = vec!["c".to_string()];
            full_args.extend(args_vec);
            let args_slice: Vec<&str> = full_args.iter().map(|s| s.as_str()).collect();
            app.handle_map_command(&args_slice);
            false
        })
    }
}

pub struct UnmapCommand;
impl AppCommand for UnmapCommand {
    fn name(&self) -> &'static str {
        "unmap"
    }
    fn help_text(&self) -> &'static str {
        "Unmap key in current mode"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            let args_slice: Vec<&str> = args_vec.iter().map(|s| s.as_str()).collect();
            app.handle_unmap_command(&args_slice, None);
            false
        })
    }
}

pub struct NunmapCommand;
impl AppCommand for NunmapCommand {
    fn name(&self) -> &'static str {
        "nunmap"
    }
    fn help_text(&self) -> &'static str {
        "Unmap key in normal mode"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            let args_slice: Vec<&str> = args_vec.iter().map(|s| s.as_str()).collect();
            app.handle_unmap_command(&args_slice, Some(crate::app::Mode::Normal));
            false
        })
    }
}

pub struct VunmapCommand;
impl AppCommand for VunmapCommand {
    fn name(&self) -> &'static str {
        "vunmap"
    }
    fn help_text(&self) -> &'static str {
        "Unmap key in visual mode"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            let args_slice: Vec<&str> = args_vec.iter().map(|s| s.as_str()).collect();
            app.handle_unmap_command(&args_slice, Some(crate::app::Mode::Visual));
            false
        })
    }
}

pub struct IunmapCommand;
impl AppCommand for IunmapCommand {
    fn name(&self) -> &'static str {
        "iunmap"
    }
    fn help_text(&self) -> &'static str {
        "Unmap key in insert mode"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            let args_slice: Vec<&str> = args_vec.iter().map(|s| s.as_str()).collect();
            app.handle_unmap_command(&args_slice, Some(crate::app::Mode::Insert));
            false
        })
    }
}

pub struct CunmapCommand;
impl AppCommand for CunmapCommand {
    fn name(&self) -> &'static str {
        "cunmap"
    }
    fn help_text(&self) -> &'static str {
        "Unmap key in command mode"
    }
    fn execute(&self, args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        let args_vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        Box::new(move |app| {
            let args_slice: Vec<&str> = args_vec.iter().map(|s| s.as_str()).collect();
            app.handle_unmap_command(&args_slice, Some(crate::app::Mode::Command("".to_string())));
            false
        })
    }
}

pub struct FuzzyFindCommand;
impl AppCommand for FuzzyFindCommand {
    fn name(&self) -> &'static str {
        "fuzzy"
    }
    fn aliases(&self) -> Vec<&'static str> {
        vec!["fz"]
    }
    fn help_text(&self) -> &'static str {
        "Open fuzzy file finder"
    }
    fn execute(&self, _args: &[&str]) -> Box<dyn FnOnce(&mut App) -> bool> {
        Box::new(|app| {
            app.enter_fuzzy_finder();
            false
        })
    }
}

// Command registry
pub type CommandRegistry = HashMap<String, Box<dyn AppCommand>>;

pub fn create_command_registry() -> CommandRegistry {
    let mut registry = HashMap::new();

    // Register all commands
    let commands: Vec<Box<dyn AppCommand>> = vec![
        Box::new(QuitCommand),
        Box::new(HelpCommand),
        Box::new(CenterCommand),
        Box::new(EditCommand),
        Box::new(ColorschemeCommand),
        Box::new(WriteCommand),
        Box::new(BufferNextCommand),
        Box::new(BufferPrevCommand),
        Box::new(BufferDeleteCommand),
        Box::new(MapCommand),
        Box::new(NmapCommand),
        Box::new(VmapCommand),
        Box::new(ImapCommand),
        Box::new(CmapCommand),
        Box::new(UnmapCommand),
        Box::new(NunmapCommand),
        Box::new(VunmapCommand),
        Box::new(IunmapCommand),
        Box::new(CunmapCommand),
        Box::new(FuzzyFindCommand),
    ];

    for cmd in commands {
        let name = cmd.name().to_string();
        registry.insert(name.clone(), cmd);
    }

    registry
}

pub fn get_all_commands() -> Vec<Box<dyn AppCommand>> {
    vec![
        Box::new(QuitCommand),
        Box::new(HelpCommand),
        Box::new(CenterCommand),
        Box::new(EditCommand),
        Box::new(ColorschemeCommand),
        Box::new(WriteCommand),
        Box::new(BufferNextCommand),
        Box::new(BufferPrevCommand),
        Box::new(BufferDeleteCommand),
        Box::new(MapCommand),
        Box::new(NmapCommand),
        Box::new(VmapCommand),
        Box::new(ImapCommand),
        Box::new(CmapCommand),
        Box::new(UnmapCommand),
        Box::new(NunmapCommand),
        Box::new(VunmapCommand),
        Box::new(IunmapCommand),
        Box::new(CunmapCommand),
        Box::new(FuzzyFindCommand),
    ]
}
