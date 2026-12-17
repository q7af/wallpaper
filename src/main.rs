use gtk::prelude::*;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

const THUMB_WIDTH: i32 = 210;
const THUMB_HEIGHT: i32 = 130;

fn hex_to_rgba(hex_str: &str, alpha: f32) -> String {
    let hex = hex_str.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return format!("rgba(30, 30, 30, {alpha})");
    }
    let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(30);
    let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(30);
    let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(30);
    format!("rgba({r}, {g}, {b}, {alpha})")
}

fn get_define(content: &str, name: &str) -> Option<String> {
    for line in content.lines() {
        let rest = line.trim().strip_prefix("@define-color ")?;
        let mut parts = rest.split_whitespace();
        let key = parts.next()?;
        let value = parts.next()?.trim_end_matches(';').to_string();
        if key == name {
            return Some(value);
        }
    }
    None
}

fn matugen_colors_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join(".cache/matugen/colors-waybar.css")
}

fn apply_matugen_theme() {
    let path = matugen_colors_path();
    let content = fs::read_to_string(path).unwrap_or_default();

    let bg = get_define(&content, "surface")
        .or_else(|| get_define(&content, "background"))
        .unwrap_or_else(|| "#1e1e1e".to_string());
    let surface_container = get_define(&content, "surface_container")
        .or_else(|| get_define(&content, "background"))
        .unwrap_or_else(|| bg.clone());
    let fg = get_define(&content, "on_surface")
        .or_else(|| get_define(&content, "on_background"))
        .unwrap_or_else(|| "#e6e6e6".to_string());
    let accent = get_define(&content, "primary")
        .or_else(|| get_define(&content, "accent"))
        .unwrap_or_else(|| "#7aa2f7".to_string());
    let selected_bg = get_define(&content, "primary_container")
        .unwrap_or_else(|| accent.clone());

    let css = format!(
        "
        window, window.background, .background {{
            background-color: {bg};
            background-image: none;
            color: {fg};
            border: none;
            box-shadow: none;
        }}
        scrolledwindow, viewport, flowbox, flowbox viewport {{
            background-color: {bg};
            background-image: none;
            border: none;
            box-shadow: none;
        }}
        flowbox {{
            padding: 10px;
        }}
        flowboxchild {{
            background-color: {card};
            background-image: none;
            border-radius: 10px;
            padding: 6px;
            margin: 4px 0;
            outline: none;
            box-shadow: none;
        }}
        flowboxchild:hover {{
            background-color: {hover};
        }}
        flowboxchild:selected {{
            background-color: {selected};
        }}
        image {{
            border-radius: 8px;
            background: transparent;
            background-image: none;
        }}
        scrollbar, scrollbar trough {{
            background: {bg};
            border: none;
        }}
        scrollbar slider {{
            min-width: 4px;
            min-height: 24px;
            border-radius: 999px;
            background-color: {scroll};
            border: none;
        }}
        combobox, button.combo {{
            background: transparent;
            background-image: none;
            color: {fg};
            border: none;
            box-shadow: none;
        }}
        combobox box.linked, combobox button {{
            background-color: {hover};
            background-image: none;
            color: {fg};
            border: none;
            border-radius: 8px;
            box-shadow: none;
            min-height: 28px;
        }}
        ",
        bg = hex_to_rgba(&bg, 1.0),
        fg = hex_to_rgba(&fg, 1.0),
        card = hex_to_rgba(&bg, 1.0),
        hover = hex_to_rgba(&surface_container, 1.0),
        selected = hex_to_rgba(&selected_bg, 1.0),
        scroll = hex_to_rgba(&accent, 0.55),
    );

    let provider = gtk::CssProvider::new();
    if provider.load_from_data(css.as_bytes()).is_ok() {
        if let Some(screen) = gdk::Screen::default() {
            gtk::StyleContext::add_provider_for_screen(
                &screen,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_USER,
            );
        }
    }
}

fn wallpaper_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let home = Path::new(&home);
    let pt = home.join("Imagens/Wallpapers");
    if pt.is_dir() {
        return pt;
    }
    let en = home.join("Pictures/Wallpapers");
    if en.is_dir() {
        return en;
    }
    pt
}

#[derive(Clone, Debug)]
struct MatugenOpts {
    mode: String,
    scheme: String,
    source_index: String, // "auto" or 0-4
}

impl Default for MatugenOpts {
    fn default() -> Self {
        Self {
            mode: "dark".to_string(),
            scheme: "scheme-tonal-spot".to_string(),
            source_index: "auto".to_string(),
        }
    }
}

fn set_wallpaper(filepath: &str, opts: &MatugenOpts) {
    let _ = Command::new("pkill").args(["-9", "swaybg"]).status();
    let _ = Command::new("swaybg")
        .args(["-i", filepath, "-m", "fill"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();

    let path = filepath.to_string();
    let opts = opts.clone();
    thread::spawn(move || {
        let mut cmd = Command::new("matugen");
        cmd.args(["image", &path, "-m", &opts.mode, "-t", &opts.scheme]);
        if opts.source_index != "auto" {
            cmd.args(["--source-color-index", &opts.source_index]);
        }
        let _ = cmd.status();
        glib::idle_add_once(|| {
            apply_matugen_theme();
        });
        let _ = Command::new("pkill").args(["-SIGUSR2", "waybar"]).status();
    });
}

fn main() {
    if gtk::init().is_err() {
        eprintln!("Falha ao inicializar o GTK.");
        return;
    }

    if let Some(settings) = gtk::Settings::default() {
        let _ = settings.set_property("gtk-application-prefer-dark-theme", true);
    }

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("Wallpapers");
    window.set_type_hint(gdk::WindowTypeHint::Utility);
    window.set_decorated(false);
    window.set_resizable(false);

    if let Some(screen) = gdk::Screen::default() {
        if let Some(visual) = screen.rgba_visual() {
            if screen.is_composited() {
                window.set_visual(Some(&visual));
            }
        }

        if let Some(display) = gdk::Display::default() {
            let monitor = display
                .primary_monitor()
                .or_else(|| display.monitor(0));
            if let Some(monitor) = monitor {
                let geometry = monitor.geometry();
                let width = 360;
                let margin = 10;
                window.set_default_size(width, geometry.height() - (margin * 2));
                window.move_(geometry.width() - width - margin, geometry.y() + margin);
            } else {
                window.set_default_size(360, 760);
            }
        }
    }

    apply_matugen_theme();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.set_margin_top(8);
    root.set_margin_bottom(8);
    root.set_margin_start(8);
    root.set_margin_end(8);

    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 6);

    let mode_combo = gtk::ComboBoxText::new();
    mode_combo.append(Some("dark"), "Dark");
    mode_combo.append(Some("light"), "Light");
    mode_combo.set_active_id(Some("dark"));
    mode_combo.set_tooltip_text(Some("Modo Matugen"));

    let scheme_combo = gtk::ComboBoxText::new();
    for (id, label) in [
        ("scheme-tonal-spot", "Tonal"),
        ("scheme-content", "Content"),
        ("scheme-expressive", "Expressive"),
        ("scheme-fidelity", "Fidelity"),
        ("scheme-fruit-salad", "Fruit"),
        ("scheme-monochrome", "Mono"),
        ("scheme-neutral", "Neutral"),
        ("scheme-rainbow", "Rainbow"),
        ("scheme-vibrant", "Vibrant"),
    ] {
        scheme_combo.append(Some(id), label);
    }
    scheme_combo.set_active_id(Some("scheme-tonal-spot"));
    scheme_combo.set_tooltip_text(Some("Esquema de cores"));

    let source_combo = gtk::ComboBoxText::new();
    source_combo.append(Some("auto"), "Auto cor");
    for i in 0..5 {
        let id = i.to_string();
        let label = format!("Cor {}", i + 1);
        source_combo.append(Some(&id), &label);
    }
    source_combo.set_active_id(Some("auto"));
    source_combo.set_tooltip_text(Some("Cor de origem da imagem"));

    controls.pack_start(&mode_combo, true, true, 0);
    controls.pack_start(&scheme_combo, true, true, 0);
    controls.pack_start(&source_combo, true, true, 0);
    root.pack_start(&controls, false, false, 0);

    let scrolled = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_overlay_scrolling(true);

    let flowbox = gtk::FlowBox::new();
    flowbox.set_valign(gtk::Align::Start);
    flowbox.set_max_children_per_line(1);
    flowbox.set_selection_mode(gtk::SelectionMode::Single);
    flowbox.set_activate_on_single_click(true);

    scrolled.add(&flowbox);
    root.pack_start(&scrolled, true, true, 0);
    window.add(&root);

    let mode_combo_c = mode_combo.clone();
    let scheme_combo_c = scheme_combo.clone();
    let source_combo_c = source_combo.clone();
    flowbox.connect_child_activated(move |_, child| {
        if let Some(widget) = child.child() {
            let filepath = widget.widget_name().to_string();
            if !filepath.is_empty() {
                let opts = MatugenOpts {
                    mode: mode_combo_c.active_id().map(|s| s.to_string()).unwrap_or_else(|| "dark".into()),
                    scheme: scheme_combo_c.active_id().map(|s| s.to_string()).unwrap_or_else(|| "scheme-tonal-spot".into()),
                    source_index: source_combo_c.active_id().map(|s| s.to_string()).unwrap_or_else(|| "auto".into()),
                };
                set_wallpaper(&filepath, &opts);
            }
        }
    });

    let (sender, receiver) = async_channel::unbounded::<String>();
    let flowbox_ui = flowbox.clone();
    glib::MainContext::default().spawn_local(async move {
        while let Ok(path_str) = receiver.recv().await {
            if let Ok(pixbuf) = gdk_pixbuf::Pixbuf::from_file_at_scale(
                &path_str,
                THUMB_WIDTH,
                THUMB_HEIGHT,
                false,
            ) {
                let image = gtk::Image::from_pixbuf(Some(&pixbuf));
                image.set_halign(gtk::Align::Center);
                image.set_valign(gtk::Align::Center);

                let item = gtk::Box::new(gtk::Orientation::Vertical, 0);
                item.set_halign(gtk::Align::Center);
                item.pack_start(&image, false, false, 0);
                item.set_widget_name(&path_str);

                flowbox_ui.insert(&item, -1);
                flowbox_ui.show_all();
            }
        }
    });

    thread::spawn(move || {
        let dir = wallpaper_dir();
        if let Ok(entries) = fs::read_dir(dir) {
            let mut paths: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|entry| entry.path()))
                .filter(|p| {
                    p.extension()
                        .and_then(|ext| ext.to_str())
                        .map(|ext| {
                            matches!(
                                ext.to_ascii_lowercase().as_str(),
                                "png" | "jpg" | "jpeg" | "webp"
                            )
                        })
                        .unwrap_or(false)
                })
                .collect();

            paths.sort();
            for path in paths {
                let _ = sender.send_blocking(path.to_string_lossy().to_string());
            }
        }
    });

    window.connect_destroy(|_| {
        gtk::main_quit();
    });

    window.show_all();
    gtk::main();
}
