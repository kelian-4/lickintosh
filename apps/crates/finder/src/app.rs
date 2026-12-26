use crate::fs::{self, Entry, Kind, Place};
use crate::palette::{Launcher, LauncherEvent};
use crate::pane::{Pane, PaneEvent};
use crate::jobs::{self, RepoState, Transfer};
use crate::scan::{Job, Scanner};
use std::sync::mpsc::Receiver;
use lickintosh_ui::chrome::{self, INSET, TOOLBAR_HEIGHT};
use lickintosh_ui::components::{self, Glyph, HeaderColumn, PromptLabels, PromptResult, SidebarIcon, SidebarItem, TabEvent, TextPrompt, TreeEvent, TreeRow};
use lickintosh_ui::files::{draw_glyph, draw_texture, draw_thumb};
use lickintosh_ui::icons::{IconTheme, mime_icon_names};
use lickintosh_ui::thumbs::Tex;
use lickintosh_ui::highlight::Token;
use lickintosh_ui::format::truncate;
use lickintosh_ui::thumbs::Thumbs;
use lickintosh_ui::theme::{self, Palette};
use lickintosh_ui::{I18n, ThemeWatcher, palette};
use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::widgets::scroll::{scroll_offset, set_scroll_offset};
use rust_glass::winit;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

const CELL_MIN_WIDTH: f32 = 122.0;
const CELL_HEIGHT: f32 = 152.0;
const ROW_HEIGHT: f32 = 26.0;
const HEADER_HEIGHT: f32 = 24.0;
const INSPECTOR_WIDTH: f32 = 280.0;
const PREVIEW_COLUMN_WIDTH: f32 = 290.0;

#[derive(Clone, Copy, PartialEq)]
enum Cmd {
    Palette,
    Share,
    DeleteNow,
    FolderFromSelection,
    FolderInside,
    AddSidebar,
    NewFile,
    CopyFolderPath,
    ToggleHidden,
    Split,
    SendOther,
    MoveOther,
    Terminal,
    Connect,
    Tag(usize),
    NewTab,
    Compress,
    Extract,
    OpenWith(usize),
    Duplicate,
    Alias,
    Info,
    GoTo,
    CloseTab,
    Open,
    Rename,
    Copy,
    Cut,
    Paste,
    Trash,
    CopyPath,
    NewFolder,
    Restore,
    EmptyTrash,
    QuickLook,
}

enum Event {
    ContextOpen(usize),
    Press(usize),
    Drag(usize, f32),
    DropHover(usize),
    Open(usize),
    Click { idx: usize, additive: bool, range: bool },
    ContextSelect(usize),
    Cmd(Cmd),
    Clear,
}

#[derive(Clone)]
struct Column {
    entries: Vec<Entry>,
    sel: Option<usize>,
}

#[derive(Clone)]
struct TabState {
    cwd: PathBuf,
    history: Vec<PathBuf>,
    position: usize,
    entries: Vec<Entry>,
    selected: HashSet<PathBuf>,
    view: usize,
    search: String,
    place: usize,
    sort_col: usize,
    sort_asc: bool,
    anchor: Option<usize>,
    cursor: Option<usize>,
    error: Option<String>,
    columns: Vec<Column>,
    col_active: usize,
}

struct RenameState {
    path: PathBuf,
    prompt: TextPrompt,
}

fn entry(ui: &mut Ui, label: &str, icon: Option<Icon>, shortcut: &str, cmd: Cmd, out: &mut Option<Cmd>) {
    let mut item = MenuItem::new(label);
    if let Some(icon) = icon {
        item = item.icon(icon);
    }
    if !shortcut.is_empty() {
        item = item.shortcut(shortcut);
    }
    if ui.add(item).clicked() {
        *out = Some(cmd);
    }
}

fn tag_row(ui: &mut Ui, out: &mut Option<Cmd>) {
    let row = ui.allocate(vec2(ui.available_width(), 24.0));
    for (i, (_, color)) in strata_core::tags::COLORS.iter().enumerate() {
        let dot = rect(row.min.x + 12.0 + 24.0 * i as f32, row.min.y + 5.0, 14.0, 14.0);
        let res = ui.interact(Id::new(("menu-tag", i)), dot.expand(4.0), Sense::Click);
        let grow = if res.hovered { 2.0 } else { 0.0 };
        ui.painter().fill(dot.expand(grow), Corner::Radius(7.0 + grow), Color::hex(*color));
        if res.clicked() {
            *out = Some(Cmd::Tag(i));
        }
    }
}

struct MenuFacts {
    in_trash: bool,
    can_paste: bool,
    archive: bool,
    folder: bool,
    count: usize,
}

fn item_menu(ui: &mut Ui, tr: &I18n, apps: &[(String, String)], facts: &MenuFacts) -> Option<Cmd> {
    let mut out = None;
    ui.spacing = 0.0;
    if facts.in_trash {
        entry(ui, tr.tr("Remettre"), None, "", Cmd::Restore, &mut out);
        entry(ui, tr.tr("Supprimer immédiatement…"), None, "", Cmd::DeleteNow, &mut out);
        ui.separator();
    }
    entry(ui, tr.tr("Ouvrir"), Some(Icon::Folder), "", Cmd::Open, &mut out);
    for (i, (name, _)) in apps.iter().take(3).enumerate() {
        entry(ui, &format!("{} {}", tr.tr("Ouvrir avec"), name), None, "", Cmd::OpenWith(i), &mut out);
    }
    entry(ui, tr.tr("Aperçu rapide"), Some(Icon::Eye), "Espace", Cmd::QuickLook, &mut out);
    entry(ui, tr.tr("Lire les informations"), Some(Icon::Info), "Ctrl I", Cmd::Info, &mut out);
    if facts.folder {
        entry(ui, tr.tr("Calculer la taille"), None, "", Cmd::Info, &mut out);
    } else {
        entry(ui, tr.tr("Partager"), Some(Icon::Share), "", Cmd::Share, &mut out);
    }
    ui.separator();
    if !facts.in_trash {
        entry(ui, tr.tr("Renommer"), Some(Icon::Pencil), "", Cmd::Rename, &mut out);
        if facts.count > 1 {
            entry(ui, tr.tr("Nouveau dossier avec la sélection"), None, "", Cmd::FolderFromSelection, &mut out);
        }
        if facts.folder && facts.count == 1 {
            entry(ui, tr.tr("Nouveau dossier à l'intérieur…"), None, "", Cmd::FolderInside, &mut out);
        }
        entry(ui, tr.tr("Compresser"), None, "", Cmd::Compress, &mut out);
        if facts.archive {
            entry(ui, tr.tr("Extraire"), None, "", Cmd::Extract, &mut out);
        }
        entry(ui, tr.tr("Dupliquer"), None, "Ctrl D", Cmd::Duplicate, &mut out);
        entry(ui, tr.tr("Mettre à la corbeille"), Some(Icon::Trash), "", Cmd::Trash, &mut out);
        ui.separator();
    }
    entry(ui, tr.tr("Copier"), Some(Icon::Copy), "Ctrl C", Cmd::Copy, &mut out);
    entry(ui, tr.tr("Couper"), None, "Ctrl X", Cmd::Cut, &mut out);
    if facts.can_paste {
        entry(ui, tr.tr("Coller"), None, "Ctrl V", Cmd::Paste, &mut out);
    }
    entry(ui, tr.tr("Copier le chemin"), Some(Icon::Link), "", Cmd::CopyPath, &mut out);
    if !facts.in_trash {
        tag_row(ui, &mut out);
        if facts.folder {
            entry(ui, tr.tr("Ajouter à la barre latérale"), None, "", Cmd::AddSidebar, &mut out);
        }
        ui.separator();
        entry(ui, tr.tr("Ouvrir un terminal ici"), None, "", Cmd::Terminal, &mut out);
    }
    out
}

fn background_menu(ui: &mut Ui, tr: &I18n, in_trash: bool, can_paste: bool) -> Option<Cmd> {
    let mut out = None;
    ui.spacing = 0.0;
    if !in_trash {
        entry(ui, tr.tr("Nouveau dossier"), Some(Icon::Plus), "Ctrl Maj N", Cmd::NewFolder, &mut out);
        entry(ui, tr.tr("Nouveau fichier"), None, "", Cmd::NewFile, &mut out);
        if can_paste {
            entry(ui, tr.tr("Coller"), None, "Ctrl V", Cmd::Paste, &mut out);
        }
        ui.separator();
        entry(ui, tr.tr("Ouvrir un terminal ici"), None, "", Cmd::Terminal, &mut out);
        entry(ui, tr.tr("Copier le chemin"), Some(Icon::Link), "", Cmd::CopyFolderPath, &mut out);
        entry(ui, tr.tr("Se connecter au serveur"), None, "Ctrl Maj K", Cmd::Connect, &mut out);
        ui.separator();
    }
    entry(ui, tr.tr("Afficher les fichiers cachés"), None, "", Cmd::ToggleHidden, &mut out);
    if in_trash {
        ui.separator();
        entry(ui, tr.tr("Vider la corbeille"), Some(Icon::Trash), "", Cmd::EmptyTrash, &mut out);
    }
    out
}


pub struct Finder {
    launcher: Option<Launcher>,
    inspector_apps: (PathBuf, Vec<(String, String)>),
    visits: std::collections::HashMap<PathBuf, u64>,
    favorites: Vec<PathBuf>,
    confirm_delete: bool,
    sidebar_visible: bool,
    sidebar_tree: bool,
    tree_open: HashSet<PathBuf>,
    tree_cache: std::collections::HashMap<PathBuf, Vec<PathBuf>>,
    focus_search: bool,
    conflict: Option<(Vec<PathBuf>, PathBuf, bool, usize)>,
    pane: Option<Pane>,
    transfers: Vec<Transfer>,
    repo: Option<RepoState>,
    repo_job: Option<Receiver<RepoState>>,
    server: Option<TextPrompt>,
    mounting: Option<Receiver<Result<(), String>>>,
    unpacking: Option<Receiver<Option<PathBuf>>>,
    notice: Option<String>,
    saved: serde_json::Map<String, serde_json::Value>,
    tags: std::collections::HashMap<PathBuf, Vec<String>>,
    inspector: bool,
    scanner: Scanner,
    searched: String,
    search_open: bool,
    waker: Option<rust_glass::Waker>,
    details: std::collections::HashMap<PathBuf, String>,
    icons: Option<IconTheme>,
    i18n: Rc<I18n>,
    watcher: Option<ThemeWatcher>,
    dark: bool,
    places: Vec<Place>,
    place: usize,
    cwd: PathBuf,
    history: Vec<PathBuf>,
    position: usize,
    entries: Vec<Entry>,
    selected: HashSet<PathBuf>,
    view: usize,
    search: String,
    show_hidden: bool,
    error: Option<String>,
    sort_col: usize,
    sort_asc: bool,
    anchor: Option<usize>,
    cursor: Option<usize>,
    reveal: Option<usize>,
    cols: usize,
    clipboard: Option<(Vec<PathBuf>, bool)>,
    rename: Option<RenameState>,
    search_focused: bool,
    thumbs: Option<Thumbs>,
    quick: bool,
    quick_path: Option<PathBuf>,
    quick_text: Option<String>,
    confirm_empty: bool,
    tabs: Vec<TabState>,
    active: usize,
    columns: Vec<Column>,
    col_active: usize,
    last_view: usize,
    drag: Option<Vec<PathBuf>>,
    press: Option<(usize, f32)>,
    drop_hover: Option<usize>,
    show_path_bar: bool,
    show_status_bar: bool,
    free: Option<u64>,
    sidebar_hover: Option<usize>,
    open_with: (PathBuf, Vec<(String, String)>),
    info: Option<Vec<(String, String)>>,
    goto: Option<TextPrompt>,
}



fn entry_icon(icons: Option<&mut IconTheme>, ctx: &mut Context, e: &Entry, places: &[Place], size: f32) -> Option<Tex> {
    let theme = icons?;
    let names = if e.is_dir { fs::folder_icon_names(&e.path, places) } else { mime_icon_names(&e.name, false) };
    theme.get(ctx, &names, size)
}

impl Finder {
    fn settings(&self) -> serde_json::Map<String, serde_json::Value> {
        let mut m = serde_json::Map::new();
        m.insert("view".into(), self.view.into());
        m.insert("sort_column".into(), self.sort_col.into());
        m.insert("sort_ascending".into(), self.sort_asc.into());
        m.insert("hidden".into(), self.show_hidden.into());
        m.insert("path_bar".into(), self.show_path_bar.into());
        m.insert("status_bar".into(), self.show_status_bar.into());
        m.insert("inspector".into(), self.inspector.into());
        m.insert("visits".into(), serde_json::Value::Object(self.visits.iter().map(|(p, n)| (p.to_string_lossy().to_string(), serde_json::Value::from(*n))).collect()));
        m.insert("favorites".into(), self.favorites.iter().map(|p| serde_json::Value::from(p.to_string_lossy().to_string())).collect());
        m
    }

    fn restore_settings(&mut self) {
        let m = lickintosh_ui::prefs::load("finder");
        let flag = |k: &str, d: bool| m.get(k).and_then(|v| v.as_bool()).unwrap_or(d);
        let number = |k: &str, max: u64| m.get(k).and_then(|v| v.as_u64()).unwrap_or(0).min(max) as usize;
        self.view = number("view", 3);
        self.sort_col = number("sort_column", 3);
        self.sort_asc = flag("sort_ascending", true);
        self.show_hidden = flag("hidden", false);
        self.show_path_bar = flag("path_bar", false);
        self.show_status_bar = flag("status_bar", true);
        self.inspector = flag("inspector", false);
        self.visits = m.get("visits").and_then(|v| v.as_object()).map(|o| o.iter().filter_map(|(k, v)| Some((PathBuf::from(k), v.as_u64()?))).collect()).unwrap_or_default();
        self.favorites = m.get("favorites").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str()).map(PathBuf::from).collect()).unwrap_or_default();
        self.refresh_places();
        self.saved = self.settings();
        self.reload();
    }

    fn persist_settings(&mut self) {
        let now = self.settings();
        if now != self.saved {
            let _ = lickintosh_ui::prefs::save("finder", &now);
            self.saved = now;
        }
    }

    pub fn with_options(start: Option<PathBuf>, view: Option<usize>) -> Self {
        let mut f = Self::new();
        f.restore_settings();
        if let Some(v) = view {
            f.view = v;
        }
        if let Some(p) = start {
            f.navigate(p);
        }
        f
    }

    pub fn new() -> Self {
        let i18n = I18n::new().with(include_str!("../assets/i18n/fr.json"), include_str!("../assets/i18n/en.json"));
        let places = fs::all_places();
        let cwd = fs::home();
        let mut f = Self {
            launcher: None,
            inspector_apps: (PathBuf::new(), Vec::new()),
            visits: std::collections::HashMap::new(),
            favorites: Vec::new(),
            confirm_delete: false,
            sidebar_visible: true,
            sidebar_tree: false,
            tree_open: HashSet::new(),
            tree_cache: std::collections::HashMap::new(),
            focus_search: false,
            conflict: None,
            pane: None,
            transfers: Vec::new(),
            repo: None,
            repo_job: None,
            server: None,
            mounting: None,
            unpacking: None,
            notice: None,
            saved: serde_json::Map::new(),
            tags: std::collections::HashMap::new(),
            inspector: false,
            scanner: Scanner::default(),
            searched: String::new(),
            search_open: false,
            waker: None,
            details: std::collections::HashMap::new(),
            icons: None,
            i18n: Rc::new(i18n),
            watcher: None,
            dark: false,
            places,
            place: 1,
            cwd: cwd.clone(),
            history: vec![cwd],
            position: 0,
            entries: Vec::new(),
            selected: HashSet::new(),
            view: 0,
            search: String::new(),
            show_hidden: false,
            error: None,
            sort_col: 0,
            sort_asc: true,
            anchor: None,
            cursor: None,
            reveal: None,
            cols: 1,
            clipboard: None,
            rename: None,
            search_focused: false,
            thumbs: None,
            quick: false,
            quick_path: None,
            quick_text: None,
            confirm_empty: false,
            tabs: Vec::new(),
            active: 0,
            columns: Vec::new(),
            col_active: 0,
            last_view: 0,
            drag: None,
            press: None,
            drop_hover: None,
            show_path_bar: false,
            show_status_bar: true,
            free: None,
            sidebar_hover: None,
            open_with: (PathBuf::new(), Vec::new()),
            info: None,
            goto: None,
        };
        f.reload();
        f.tabs = vec![f.capture_tab()];
        f
    }

    fn capture_tab(&self) -> TabState {
        TabState {
            cwd: self.cwd.clone(),
            history: self.history.clone(),
            position: self.position,
            entries: self.entries.clone(),
            selected: self.selected.clone(),
            view: self.view,
            search: self.search.clone(),
            place: self.place,
            sort_col: self.sort_col,
            sort_asc: self.sort_asc,
            anchor: self.anchor,
            cursor: self.cursor,
            error: self.error.clone(),
            columns: self.columns.clone(),
            col_active: self.col_active,
        }
    }

    fn restore_tab(&mut self, t: TabState) {
        self.cwd = t.cwd;
        self.history = t.history;
        self.position = t.position;
        self.entries = t.entries;
        self.selected = t.selected;
        self.view = t.view;
        self.search = t.search;
        self.place = t.place;
        self.sort_col = t.sort_col;
        self.sort_asc = t.sort_asc;
        self.anchor = t.anchor;
        self.cursor = t.cursor;
        self.error = t.error;
        self.columns = t.columns;
        self.col_active = t.col_active;
        self.last_view = self.view;
    }

    fn new_tab(&mut self) {
        let cur = self.capture_tab();
        self.tabs[self.active] = cur.clone();
        self.tabs.insert(self.active + 1, cur);
        self.active += 1;
    }

    fn switch_tab(&mut self, to: usize) {
        if to == self.active || to >= self.tabs.len() {
            return;
        }
        let cur = self.capture_tab();
        self.tabs[self.active] = cur;
        self.active = to;
        let t = self.tabs[to].clone();
        self.restore_tab(t);
    }

    fn close_tab(&mut self, i: usize) {
        if self.tabs.len() < 2 || i >= self.tabs.len() {
            return;
        }
        let cur = self.capture_tab();
        self.tabs[self.active] = cur;
        self.tabs.remove(i);
        if i < self.active {
            self.active -= 1;
        } else if i == self.active {
            self.active = self.active.min(self.tabs.len() - 1);
        }
        let t = self.tabs[self.active].clone();
        self.restore_tab(t);
    }

    fn bars_height(&self) -> f32 {
        (if self.show_path_bar && self.cwd != std::path::Path::new(fs::RECENT) { 26.0 } else { 0.0 }) + (if self.show_status_bar { 24.0 } else { 0.0 })
    }

    fn bottom_bars(&mut self, ctx: &mut Context, f: chrome::Frame, pal: &Palette) {
        let tr = self.i18n.clone();
        let x = f.content.min.x;
        let w = f.content.width();
        let mut y = f.screen.max.y;
        if self.show_status_bar {
            y -= 24.0;
            let n = self.entries.len();
            let items = if n == 1 { tr.tr("élément").to_string() } else { tr.tr("éléments").to_string() };
            let mut text = if self.selected.is_empty() {
                format!("{n} {items}")
            } else {
                format!("{} {} {n} {items}", self.selected.len(), tr.tr("sélectionné sur"))
            };
            if let Some(free) = self.free {
                text.push_str(&format!(", {} {}", fs::format_size(free, tr.tr("o")), tr.tr("disponibles")));
            }
            if let Some(branch) = self.repo.as_ref().and_then(|r| r.branch.as_ref()) {
                text.push_str(&format!("  ·  git : {branch}"));
            }
            components::status_bar(ctx, "status-bar", rect(x, y, w, 24.0), &text, pal);
        }
        if self.show_path_bar && self.cwd != std::path::Path::new(fs::RECENT) {
            y -= 26.0;
            let mut paths: Vec<PathBuf> = Vec::new();
            let mut segments: Vec<String> = Vec::new();
            let mut acc = PathBuf::new();
            for comp in self.cwd.components() {
                acc.push(comp);
                let name = match comp {
                    std::path::Component::RootDir => "/".to_string(),
                    other => other.as_os_str().to_string_lossy().to_string(),
                };
                paths.push(acc.clone());
                segments.push(name);
            }
            if let Some(i) = components::path_bar(ctx, "path-bar", rect(x, y, w, 26.0), &segments, pal) {
                self.navigate(paths[i].clone());
            }
        }
    }

    fn goto_dialog(&mut self, ctx: &mut Context) {
        let Some(mut st) = self.goto.take() else { return };
        let tr = self.i18n.clone();
        let labels = PromptLabels {
            title: tr.tr("Aller au dossier"),
            hint: tr.tr("Chemin"),
            error: tr.tr("Ce dossier est introuvable"),
            ok: tr.tr("Aller"),
            cancel: tr.tr("Annuler"),
        };
        match components::text_prompt(ctx, "goto", &mut st, &labels) {
            PromptResult::Cancel => {}
            PromptResult::Open => self.goto = Some(st),
            PromptResult::Commit => {
                let raw = st.value.trim().to_string();
                let home = std::env::var("HOME").unwrap_or_default();
                let expanded = if let Some(rest) = raw.strip_prefix('~') { format!("{home}{rest}") } else { raw };
                let p = PathBuf::from(expanded);
                if p.is_dir() {
                    self.navigate(p);
                } else {
                    st.error = true;
                    self.goto = Some(st);
                }
            }
        }
    }

    fn info_dialog(&mut self, ctx: &mut Context) {
        let Some(rows) = self.info.take() else { return };
        let tr = self.i18n.clone();
        let mut open = true;
        components::info_dialog(ctx, "info", &mut open, tr.tr("Informations"), &rows);
        if open {
            self.info = Some(rows);
        }
    }

    fn tab_title(&self, i: usize) -> String {
        let path = if i == self.active { &self.cwd } else { &self.tabs[i].cwd };
        path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "/".into())
    }

    fn tab_height(&self) -> f32 {
        if self.tabs.len() > 1 { 30.0 } else { 0.0 }
    }

    fn rebuild_columns(&mut self) {
        if self.view != 2 {
            return;
        }
        self.columns = vec![Column { entries: self.entries.clone(), sel: None }];
        self.col_active = 0;
    }

    fn col_select(&mut self, col: usize, idx: usize) {
        if col >= self.columns.len() || idx >= self.columns[col].entries.len() {
            return;
        }
        self.columns.truncate(col + 1);
        self.columns[col].sel = Some(idx);
        self.col_active = col;
        let e = self.columns[col].entries[idx].clone();
        self.selected.clear();
        self.selected.insert(e.path.clone());
        if e.is_dir
            && let Ok(entries) = fs::read_dir(&e.path, self.show_hidden)
        {
            self.columns.push(Column { entries, sel: None });
        }
    }

    fn col_entry(&self) -> Option<Entry> {
        self.columns.iter().rev().find_map(|c| c.sel.and_then(|i| c.entries.get(i).cloned()))
    }

    fn current_entry(&self) -> Option<Entry> {
        if self.view == 2 { self.col_entry() } else { self.first_selected().map(|i| self.entries[i].clone()) }
    }

    fn col_move(&mut self, delta: isize) {
        let Some(col) = self.columns.get(self.col_active) else { return };
        let n = col.entries.len() as isize;
        if n == 0 {
            return;
        }
        let next = match col.sel {
            Some(i) => (i as isize + delta).clamp(0, n - 1) as usize,
            None => 0,
        };
        self.col_select(self.col_active, next);
    }

    fn col_right(&mut self) {
        if self.col_active + 1 < self.columns.len() && !self.columns[self.col_active + 1].entries.is_empty() {
            let c = self.col_active + 1;
            self.col_select(c, 0);
        }
    }

    fn col_left(&mut self) {
        if self.col_active > 0 {
            self.columns.truncate(self.col_active);
            self.col_active -= 1;
        }
    }

    fn reload(&mut self) {
        self.scanner.cancel();
        self.searched.clear();
        self.details.clear();
        self.tree_cache.clear();
        self.tags.clear();
        match fs::read_dir(&self.cwd, self.show_hidden) {
            Ok(mut e) => {
                if !fs::is_virtual(&self.cwd) {
                    fs::sort_entries(&mut e, self.sort_col, self.sort_asc);
                }
                self.entries = e;
                self.error = None;
            }
            Err(e) => {
                self.entries.clear();
                self.error = Some(e);
            }
        }
        self.selected.clear();
        self.anchor = None;
        self.cursor = None;
        self.rebuild_columns();
        self.free = fs::free_space(&self.cwd);
        self.repo = None;
        self.repo_job = (!fs::is_virtual(&self.cwd)).then(|| {
            let dir = self.cwd.clone();
            jobs::spawn(self.waker.clone(), move || jobs::repo_state(dir))
        });
        let job = if self.cwd == std::path::Path::new(fs::LARGE) {
            Some(Job::Large)
        } else if self.cwd == std::path::Path::new(fs::DUPLICATES) {
            Some(Job::Duplicates)
        } else {
            self.cwd.to_str().and_then(|s| s.strip_prefix(fs::TAG)).map(|t| Job::Tag(t.to_string()))
        };
        if let Some(job) = job {
            self.scanner.start(job, fs::home(), self.waker.clone());
        }
    }

    fn pump_scan(&mut self) {
        if let Some(paths) = self.scanner.poll() {
            self.entries = paths.into_iter().filter_map(fs::entry_from).collect();
            self.selected.clear();
            self.cursor = None;
            self.anchor = None;
            self.rebuild_columns();
        }
        if fs::is_virtual(&self.cwd) {
            return;
        }
        let query = self.search.trim().to_string();
        if query == self.searched {
            return;
        }
        if query.chars().count() >= 2 {
            self.searched = query.clone();
            self.selected.clear();
            self.scanner.start(Job::Search(query), self.cwd.clone(), self.waker.clone());
        } else if !self.searched.is_empty() {
            self.reload();
        }
    }

    fn navigate(&mut self, path: PathBuf) {
        if fs::read_dir(&path, self.show_hidden).is_err() {
            self.error = Some(self.i18n.tr("Impossible d'ouvrir ce dossier").to_string());
            return;
        }
        if !fs::is_virtual(&path) {
            *self.visits.entry(path.clone()).or_insert(0) += 1;
        }
        self.history.truncate(self.position + 1);
        self.history.push(path.clone());
        self.position = self.history.len() - 1;
        self.cwd = path;
        self.search.clear();
        self.search_open = false;
        self.reload();
        self.sync_place();
    }

    fn sync_place(&mut self) {
        if let Some(i) = self.places.iter().position(|p| p.path == self.cwd) {
            self.place = i;
        }
    }

    fn refresh_places(&mut self) {
        let current = self.places.get(self.place).map(|p| p.path.clone());
        let mut fresh = fs::all_places();
        let folder_place = |path: &std::path::Path, section: u8| Place {
            label: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            translate: false,
            ejectable: false,
            section,
            symbolic: &["folder"],
            path: path.to_path_buf(),
            icon: Icon::Folder,
        };
        let after_favorites = fresh.iter().position(|p| p.section != fs::FAVORITES).unwrap_or(fresh.len());
        let pinned: Vec<PathBuf> = self.favorites.iter().filter(|p| p.is_dir()).cloned().collect();
        for (k, p) in pinned.iter().enumerate() {
            fresh.insert(after_favorites + k, folder_place(p, fs::FAVORITES));
        }
        let mut ranked: Vec<(&PathBuf, u64)> = self.visits.iter().map(|(p, n)| (p, *n)).collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        let home = fs::home();
        let frequent: Vec<PathBuf> = ranked
            .into_iter()
            .filter(|(p, n)| *n >= 3 && **p != home && p.as_path() != std::path::Path::new("/") && !p.starts_with(fs::trash_files_dir()) && !fresh.iter().any(|x| &x.path == *p) && p.is_dir())
            .take(5)
            .map(|(p, _)| p.clone())
            .collect();
        let after_favorites = fresh.iter().position(|p| p.section != fs::FAVORITES).unwrap_or(fresh.len());
        for (k, p) in frequent.iter().enumerate() {
            fresh.insert(after_favorites + k, folder_place(p, fs::FREQUENT));
        }
        if fresh.len() == self.places.len() && fresh.iter().zip(self.places.iter()).all(|(a, b)| a.path == b.path) {
            return;
        }
        self.places = fresh;
        self.place = current.and_then(|c| self.places.iter().position(|p| p.path == c)).unwrap_or(0);
    }

    fn step(&mut self, back: bool) {
        if back && self.position > 0 {
            self.position -= 1;
        } else if !back && self.position + 1 < self.history.len() {
            self.position += 1;
        } else {
            return;
        }
        self.cwd = self.history[self.position].clone();
        self.reload();
        self.sync_place();
    }

    fn parent(&mut self) {
        if let Some(p) = self.cwd.parent() {
            self.navigate(p.to_path_buf());
        }
    }

    fn trash_selected(&mut self) {
        if self.cwd == fs::trash_files_dir() || self.selected.is_empty() {
            return;
        }
        for p in self.selected.iter() {
            let _ = trash::delete(p);
        }
        self.reload();
    }

    fn open_entry(&mut self, index: usize) {
        let Some(e) = self.entries.get(index).cloned() else { return };
        if e.is_dir {
            self.navigate(e.path);
        } else if e.kind == Kind::Archive {
            let path = e.path.clone();
            self.unpacking = Some(jobs::spawn(self.waker.clone(), move || fs::unpack_to_cache(&path)));
        } else {
            fs::open(&e.path);
        }
    }

    fn visible(&self) -> Vec<usize> {
        let q = self.search.to_lowercase();
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| q.is_empty() || e.name.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }

    fn select_only(&mut self, idx: usize) {
        self.selected.clear();
        self.selected.insert(self.entries[idx].path.clone());
        self.anchor = Some(idx);
        self.cursor = Some(idx);
    }

    fn select_range(&mut self, idx: usize) {
        let vis = self.visible();
        let from = self.anchor.and_then(|a| vis.iter().position(|&i| i == a)).unwrap_or(0);
        let to = vis.iter().position(|&i| i == idx).unwrap_or(0);
        let (lo, hi) = (from.min(to), from.max(to));
        self.selected.clear();
        for &i in &vis[lo..=hi] {
            self.selected.insert(self.entries[i].path.clone());
        }
        self.cursor = Some(idx);
    }

    fn move_cursor(&mut self, delta: isize, extend: bool) {
        let vis = self.visible();
        if vis.is_empty() {
            return;
        }
        let pos = self.cursor.and_then(|c| vis.iter().position(|&i| i == c));
        let next = match pos {
            Some(p) => (p as isize + delta).clamp(0, vis.len() as isize - 1) as usize,
            None if delta >= 0 => 0,
            None => vis.len() - 1,
        };
        let idx = vis[next];
        if extend {
            self.select_range(idx);
        } else {
            self.select_only(idx);
        }
        self.reveal = Some(next);
    }

    fn first_selected(&self) -> Option<usize> {
        let vis = self.visible();
        vis.into_iter().find(|&i| self.selected.contains(&self.entries[i].path))
    }

    fn start_rename(&mut self, path: PathBuf) {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.rename = Some(RenameState { path, prompt: TextPrompt::new(name) });
    }

    fn select_paths(&mut self, paths: Vec<PathBuf>) {
        self.selected.clear();
        for p in paths {
            if let Some(i) = self.entries.iter().position(|e| e.path == p) {
                self.anchor = Some(i);
                self.cursor = Some(i);
                self.selected.insert(p);
            }
        }
    }

    fn apply(&mut self, ctx: &mut Context, cmd: Cmd) {
        let tr = self.i18n.clone();
        let suffix = tr.tr("copie").to_string();
        match cmd {
            Cmd::Tag(i) => {
                if let Some((name, _)) = strata_core::tags::COLORS.get(i) {
                    for p in &self.selected {
                        let _ = strata_core::tags::toggle(p, name);
                    }
                    self.tags.clear();
                }
            }
            Cmd::NewTab => self.new_tab(),
            Cmd::Palette => self.launcher = Some(Launcher::new(self.launcher_folders())),
            Cmd::Share => {
                let files: Vec<PathBuf> = self.selected.iter().filter(|p| p.is_file()).cloned().collect();
                if !files.is_empty() {
                    fs::share(&files);
                }
            }
            Cmd::DeleteNow => self.confirm_delete = !self.selected.is_empty(),
            Cmd::FolderFromSelection => {
                let paths: Vec<PathBuf> = self.selected.iter().cloned().collect();
                if let Ok(dir) = fs::create_folder(&self.cwd, tr.tr("Dossier sans titre")) {
                    self.start_transfer(paths, dir.clone(), true);
                    self.reload();
                    self.select_paths(vec![dir.clone()]);
                    self.start_rename(dir);
                }
            }
            Cmd::FolderInside => {
                if let Some(e) = self.current_entry().filter(|e| e.is_dir)
                    && let Ok(dir) = fs::create_folder(&e.path, tr.tr("Dossier sans titre"))
                {
                    self.navigate(e.path);
                    self.select_paths(vec![dir.clone()]);
                    self.start_rename(dir);
                }
            }
            Cmd::AddSidebar => {
                for p in self.selected.iter().filter(|p| p.is_dir()) {
                    if !self.favorites.contains(p) {
                        self.favorites.push(p.clone());
                    }
                }
                self.refresh_places();
            }
            Cmd::NewFile => {
                let p = fs::unique_path(&self.cwd, tr.tr("Fichier sans titre.txt"), "2");
                if !fs::is_virtual(&self.cwd) && std::fs::OpenOptions::new().write(true).create_new(true).open(&p).is_ok() {
                    self.reload();
                    self.select_paths(vec![p.clone()]);
                    self.start_rename(p);
                }
            }
            Cmd::CopyFolderPath => ctx.copy_text(self.cwd.to_string_lossy().to_string()),
            Cmd::ToggleHidden => {
                self.show_hidden = !self.show_hidden;
                self.reload();
            }
            Cmd::Split => {
                self.pane = match self.pane {
                    Some(_) => None,
                    None => Some(Pane::new(if fs::is_virtual(&self.cwd) { fs::home() } else { self.cwd.clone() }, self.show_hidden)),
                };
            }
            Cmd::SendOther | Cmd::MoveOther => {
                if let Some(target) = self.pane.as_ref().map(|p| p.cwd.clone())
                    && !self.selected.is_empty()
                {
                    let paths = self.selected.iter().cloned().collect();
                    self.transfer(paths, target, cmd == Cmd::MoveOther);
                }
            }
            Cmd::Terminal => {
                if !fs::is_virtual(&self.cwd) {
                    fs::open_terminal(&self.cwd);
                }
            }
            Cmd::Connect => self.server = Some(TextPrompt::new("sftp://".to_string())),
            Cmd::Compress => {
                let paths: Vec<PathBuf> = self.selected.iter().cloned().collect();
                if let Some(d) = fs::compress(&paths, &self.cwd, tr.tr("Archive")) {
                    self.reload();
                    self.select_paths(vec![d]);
                }
            }
            Cmd::Extract => {
                if let Some(e) = self.current_entry() {
                    fs::extract(&e.path, &self.cwd);
                    self.reload();
                }
            }
            Cmd::OpenWith(i) => {
                if let (Some(e), Some((_, id))) = (self.current_entry(), self.open_with.1.get(i)) {
                    fs::launch_with(id, &e.path);
                }
            }
            Cmd::CloseTab => self.close_tab(self.active),
            Cmd::Open if self.view == 2 => {
                if let Some(e) = self.col_entry() {
                    if e.is_dir {
                        self.navigate(e.path);
                    } else {
                        fs::open(&e.path);
                    }
                }
            }
            Cmd::Open => {
                for i in self.visible() {
                    if self.selected.contains(&self.entries[i].path) {
                        self.open_entry(i);
                        break;
                    }
                }
            }
            Cmd::Rename => {
                if let Some(e) = self.current_entry() {
                    self.start_rename(e.path);
                }
            }
            Cmd::Copy | Cmd::Cut => {
                if !self.selected.is_empty() {
                    self.clipboard = Some((self.selected.iter().cloned().collect(), cmd == Cmd::Cut));
                }
            }
            Cmd::Paste => {
                if let Some((paths, cut)) = self.clipboard.clone() {
                    let cwd = self.cwd.clone();
                    if !fs::is_virtual(&cwd) {
                        self.transfer(paths, cwd, cut);
                        if cut {
                            self.clipboard = None;
                        }
                    }
                }
            }
            Cmd::Trash => self.trash_selected(),
            Cmd::CopyPath => {
                let text: Vec<String> = self.selected.iter().map(|p| p.to_string_lossy().to_string()).collect();
                if !text.is_empty() {
                    ctx.copy_text(text.join("\n"));
                }
            }
            Cmd::QuickLook => {
                if self.current_entry().is_some() {
                    self.quick = !self.quick;
                    self.quick_path = None;
                }
            }
            Cmd::Restore => {
                if let Ok(items) = trash::os_limited::list() {
                    let wanted: Vec<_> = items.into_iter().filter(|it| self.selected.iter().any(|p| fs::trashed_as(&it.id, p))).collect();
                    let _ = trash::os_limited::restore_all(wanted);
                }
                self.reload();
            }
            Cmd::EmptyTrash => {
                self.confirm_empty = true;
            }
            Cmd::Duplicate => {
                let mut made = Vec::new();
                for p in self.selected.clone() {
                    if let Ok(d) = fs::copy_into(&p, &self.cwd, &suffix) {
                        made.push(d);
                    }
                }
                self.reload();
                self.select_paths(made);
            }
            Cmd::Alias => {
                let alias = tr.tr("alias").to_string();
                let mut made = Vec::new();
                for p in self.selected.clone() {
                    if let Ok(d) = fs::make_alias(&p, &self.cwd, &alias) {
                        made.push(d);
                    }
                }
                self.reload();
                self.select_paths(made);
            }
            Cmd::Info => {
                if let Some(e) = self.current_entry() {
                    let (size, items) = if e.is_dir { fs::dir_size(&e.path, 50000) } else { (e.size, 0) };
                    let mut rows = vec![
                        (tr.tr("Nom").to_string(), e.name.clone()),
                        (tr.tr("Type").to_string(), tr.tr(fs::kind_label(e.kind)).to_string()),
                        (tr.tr("Taille").to_string(), fs::format_size(size, tr.tr("o"))),
                    ];
                    if e.is_dir {
                        rows.push((tr.tr("Contenu").to_string(), format!("{items}")));
                    }
                    rows.push((tr.tr("Emplacement").to_string(), e.path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()));
                    rows.push((tr.tr("Date de modification").to_string(), fs::format_date(e.modified)));
                    if let Ok(m) = std::fs::metadata(&e.path) {
                        use std::os::unix::fs::PermissionsExt;
                        rows.push((tr.tr("Permissions").to_string(), format!("{:o}", m.permissions().mode() & 0o7777)));
                    }
                    self.info = Some(rows);
                }
            }
            Cmd::GoTo => {
                self.goto = Some(TextPrompt::new(self.cwd.to_string_lossy().to_string()));
            }
            Cmd::NewFolder => {
                if let Ok(p) = fs::create_folder(&self.cwd, tr.tr("Dossier sans titre")) {
                    self.reload();
                    self.select_paths(vec![p.clone()]);
                    self.start_rename(p);
                }
            }
        }
    }

    fn shortcuts(&mut self, ctx: &mut Context) {
        if self.rename.is_some() || self.search_focused || self.launcher.is_some() {
            return;
        }
        let mods = ctx.input.modifiers;
        if mods.command {
            if ctx.input.take_key(Key::Char('[')) {
                self.step(true);
            }
            if ctx.input.take_key(Key::Char(']')) {
                self.step(false);
            }
            if ctx.input.take_key(Key::Up) {
                self.parent();
            }
            if ctx.input.take_key(Key::Backspace) {
                self.apply(ctx, Cmd::Trash);
            }
            if mods.shift && ctx.input.take_key(Key::Char('.')) {
                self.show_hidden = !self.show_hidden;
                self.reload();
            }
            if ctx.input.take_key(Key::Right) {
                self.apply(ctx, if mods.shift { Cmd::MoveOther } else { Cmd::SendOther });
            }
            if mods.shift && ctx.input.take_key(Key::Char('d')) {
                self.apply(ctx, Cmd::Split);
            }
            if ctx.input.take_key(Key::Char('k')) {
                self.apply(ctx, if mods.shift { Cmd::Connect } else { Cmd::Palette });
            }
            if ctx.input.take_key(Key::Char('t')) {
                self.apply(ctx, Cmd::NewTab);
            }
            if ctx.input.take_key(Key::Char('w')) {
                self.apply(ctx, Cmd::CloseTab);
            }
            if ctx.input.take_key(Key::Tab) {
                let n = self.tabs.len();
                let to = if mods.shift { (self.active + n - 1) % n } else { (self.active + 1) % n };
                self.switch_tab(to);
            }
            if mods.shift && ctx.input.take_key(Key::Char('g')) {
                self.apply(ctx, Cmd::GoTo);
            }
            if ctx.input.take_key(Key::Char('d')) {
                self.apply(ctx, Cmd::Duplicate);
            }
            if ctx.input.take_key(Key::Char('l')) {
                self.apply(ctx, Cmd::Alias);
            }
            if mods.shift && ctx.input.take_key(Key::Char('i')) {
                self.inspector = !self.inspector;
            }
            if ctx.input.take_key(Key::Char('i')) {
                self.apply(ctx, Cmd::Info);
            }
            if mods.shift && ctx.input.take_key(Key::Char('n')) {
                self.apply(ctx, Cmd::NewFolder);
            }
            if ctx.input.take_key(Key::Char('a')) {
                for i in self.visible() {
                    self.selected.insert(self.entries[i].path.clone());
                }
            }
            if ctx.input.take_key(Key::Char('c')) {
                self.apply(ctx, Cmd::Copy);
            }
            if ctx.input.take_key(Key::Char('x')) {
                self.apply(ctx, Cmd::Cut);
            }
            if ctx.input.take_key(Key::Char('v')) {
                self.apply(ctx, Cmd::Paste);
            }
            return;
        }
        if self.view == 2 {
            if ctx.input.take_key(Key::Down) {
                self.col_move(1);
            }
            if ctx.input.take_key(Key::Up) {
                self.col_move(-1);
            }
            if ctx.input.take_key(Key::Right) {
                self.col_right();
            }
            if ctx.input.take_key(Key::Left) {
                self.col_left();
            }
            if ctx.input.take_key(Key::Enter) {
                self.apply(ctx, Cmd::Open);
            }
            if ctx.input.take_key(Key::Space) {
                self.apply(ctx, Cmd::QuickLook);
            }
            return;
        }
        let extend = mods.shift;
        let cols = if self.view == 0 { self.cols as isize } else { 1 };
        if ctx.input.take_key(Key::Down) {
            self.move_cursor(cols, extend);
        }
        if ctx.input.take_key(Key::Up) {
            self.move_cursor(-cols, extend);
        }
        if self.view == 0 || self.view == 3 {
            if ctx.input.take_key(Key::Right) {
                self.move_cursor(1, extend);
            }
            if ctx.input.take_key(Key::Left) {
                self.move_cursor(-1, extend);
            }
        }
        if ctx.input.take_key(Key::Enter) {
            self.apply(ctx, Cmd::Open);
        }
        if ctx.input.take_key(Key::Space) {
            self.apply(ctx, Cmd::QuickLook);
        }
        if ctx.input.take_key(Key::Escape) {
            self.selected.clear();
        }
        if ctx.input.take_key(Key::Delete) {
            self.apply(ctx, Cmd::Trash);
        }
    }

    fn page(&mut self, ctx: &mut Context, f: chrome::Frame, pal: &Palette) {
        let tr = self.i18n.clone();
        let visible = self.visible();
        let mut events: Vec<Event> = Vec::new();
        let view = self.view;
        let in_trash = self.cwd == fs::trash_files_dir();
        let can_paste = self.clipboard.is_some();
        let reveal = self.reveal.take();
        let hover_prev = self.drop_hover;
        let open_with = &self.open_with.1;
        self.drop_hover = None;
        let bars = self.bars_height();
        let bottom = 0.0;
        let tab_h = self.tab_height();
        let dragging = self.drag.clone();
        let entries = &self.entries;
        let selected = &self.selected;
        let mut thumbs = self.thumbs.as_mut();
        let details = &mut self.details;
        let changes = self.repo.as_ref().map(|r| &r.changes);
        let tags = &mut self.tags;
        let mut icons = self.icons.as_mut();
        let places = &self.places;
        let message = if let Some(e) = &self.error {
            Some(e.clone())
        } else if entries.is_empty() && self.scanner.running() {
            Some(tr.tr("Analyse en cours…").to_string())
        } else if entries.is_empty() {
            Some(tr.tr("Dossier vide").to_string())
        } else if visible.is_empty() {
            Some(tr.tr("Aucun résultat").to_string())
        } else {
            None
        };
        let width = (f.content.width() - 28.0).max(CELL_MIN_WIDTH);
        let cols = ((width / CELL_MIN_WIDTH) as usize).max(1);
        let cell = vec2((width / cols as f32).floor(), CELL_HEIGHT);
        let top = if view == 0 { 10.0 } else { 0.0 };
        let mut page_rect = f.content.shrink2(vec2(INSET, 0.0));
        page_rect.max.y -= bars;
        if view == 0 {
            page_rect.min.x = f.content.min.x + 14.0;
            page_rect.max.x = f.content.max.x - 14.0;
        }
        page_rect.min.y = TOOLBAR_HEIGHT + 2.0 * INSET + tab_h + if view == 1 { HEADER_HEIGHT } else { 0.0 };
        region(ctx, "page", page_rect, |ui| {
            let bg = ui.interact(Id::new("page-bg"), page_rect, Sense::Click);
            if bg.clicked() {
                events.push(Event::Clear);
            }
            let bg_pid = bg.id.with("ctx");
            let mut bg_cmd = None;
            context_menu(ui.ctx, &bg, 220.0, |ui| {
                bg_cmd = background_menu(ui, &tr, in_trash, can_paste);
                if bg_cmd.is_some() {
                    ui.ctx.set_popup(bg_pid, false);
                }
            });
            if let Some(c) = bg_cmd {
                events.push(Event::Cmd(c));
            }
            if let Some(m) = &message {
                ui.in_rect(Id::new("empty"), rect(f.content.min.x, f.screen.center().y - 20.0, f.content.width(), 40.0), |ui| {
                    ui.align = Align::Center;
                    ui.secondary(m);
                });
                return;
            }
            let area_h = page_rect.height() - top - bottom;
            if let Some(pos) = reveal {
                let (row, rh) = if view == 0 { (pos / cols, cell.y) } else { (pos, ROW_HEIGHT) };
                let id = if view == 0 { "files" } else { "list" };
                let off = scroll_offset(ui, id);
                let item_top = row as f32 * rh;
                let mut y = off.y;
                if item_top < y {
                    y = item_top;
                } else if item_top + rh > y + area_h {
                    y = item_top + rh - area_h;
                }
                if y != off.y {
                    set_scroll_offset(ui, id, vec2(off.x, y));
                }
            }
            let handle = |ui: &mut Ui, res: &Response, idx: usize, e: &Entry, events: &mut Vec<Event>| {
                let pid = res.id.with("ctx");
                if res.pressed {
                    events.push(Event::Press(idx));
                }
                if res.held {
                    let d = res.delta;
                    events.push(Event::Drag(idx, (d.x * d.x + d.y * d.y).sqrt()));
                }
                if let Some(paths) = &dragging
                    && e.is_dir
                    && !paths.contains(&e.path)
                    && ui.ctx.input.pointer.map(|p| res.rect.contains(p)).unwrap_or(false)
                {
                    events.push(Event::DropHover(idx));
                }
                if res.secondary_clicked {
                    events.push(Event::ContextOpen(idx));
                    if !selected.contains(&e.path) {
                        events.push(Event::ContextSelect(idx));
                    }
                }
                let mut cmd = None;
                context_menu(ui.ctx, res, 250.0, |ui| {
                    let facts = MenuFacts { in_trash, can_paste, archive: e.kind == Kind::Archive, folder: e.is_dir, count: if selected.contains(&e.path) { selected.len() } else { 1 } };
                    cmd = item_menu(ui, &tr, open_with, &facts);
                    if cmd.is_some() {
                        ui.ctx.set_popup(pid, false);
                    }
                });
                if let Some(c) = cmd {
                    events.push(Event::Cmd(c));
                }
                if res.double_clicked {
                    events.push(Event::Open(idx));
                } else if res.clicked() {
                    let m = ui.ctx.input.modifiers;
                    events.push(Event::Click { idx, additive: m.command, range: m.shift });
                }
            };
            if view == 0 {
                let rows = visible.len().div_ceil(cols);
                ui.spacing = 0.0;
                ScrollArea::new().id("files").insets(top, bottom).show_rows(ui, cell.y, rows, |ui, range| {
                    ui.spacing = 0.0;
                    for r in range {
                        ui.horizontal(|ui| {
                            for c in 0..cols {
                                let Some(&idx) = visible.get(r * cols + c) else { break };
                                let e = &entries[idx];
                                let detail = details.entry(e.path.clone()).or_insert_with(|| {
                                    if e.is_dir {
                                        let n = std::fs::read_dir(&e.path).map(|r| r.flatten().filter(|x| !x.file_name().to_string_lossy().starts_with('.')).count()).unwrap_or(0);
                                        format!("{n} {}", tr.tr(if n == 1 { "élément" } else { "éléments" }))
                                    } else if let Some((w, h)) = (e.kind == Kind::Image).then(|| lickintosh_ui::thumbs::dimensions(&e.path)).flatten() {
                                        format!("{w} × {h}")
                                    } else {
                                        fs::format_size(e.size, tr.tr("o"))
                                    }
                                });
                                let detail_l = ui.layout_text(detail, &TextStyle::new(11.0));
                                let marks = tags.entry(e.path.clone()).or_insert_with(|| strata_core::tags::read(&e.path));
                                let name = lickintosh_ui::format::truncate_middle(&e.name, 24);
                                let layout = ui.layout_text(&name, &TextStyle::new(13.0).wrap(106.0));
                                let res = ui.allocate_response(cell, Sense::Drag);
                                let is_sel = selected.contains(&e.path);
                                let tex = if lickintosh_ui::thumbs::supported(&e.path) && !e.is_dir { thumbs.as_mut().and_then(|t| t.get(&e.path)) } else { None };
                                let thumb_a = if tex.is_some() { ui.ctx.animate_bool(Id::new(("fth", &e.path)), true, Tuning::SNAP) } else { 0.0 };
                                let sel_a = ui.ctx.animate_bool(Id::new(("fsel", &e.path)), is_sel, Tuning::SNAP);
                                let hov_a = ui.ctx.animate_bool(Id::new(("fhov", &e.path)), res.hovered && !is_sel, Tuning::SNAP);
                                let glyph = if tex.is_none() { entry_icon(icons.as_deref_mut(), ui.ctx, e, places, 72.0) } else { None };
                                let mut p = ui.painter();
                                let body = res.rect.shrink(2.0);
                                let icon_center = vec2(res.rect.center().x, res.rect.min.y + 47.0);
                                let label = Rect { min: vec2(res.rect.min.x + 4.0, res.rect.min.y + 92.0), max: vec2(res.rect.max.x - 4.0, res.rect.min.y + 92.0 + layout.size.y) };
                                if Some(idx) == hover_prev {
                                    p.fill(body, Corner::Radius(12.0), pal.accent.alpha(0.3));
                                    p.stroke(body, Corner::Radius(12.0), 2.0, pal.accent);
                                }
                                if hov_a > 0.01 {
                                    p.fill(Rect::from_center_size(icon_center, vec2(82.0, 82.0)), Corner::Radius(7.4), Color::black(0.05 * hov_a));
                                }
                                if sel_a > 0.01 {
                                    p.fill(Rect::from_center_size(icon_center, vec2(82.0, 82.0)), Corner::Radius(7.4), components::fade(Color::black(0.12), sel_a));
                                    let pill = Rect::from_center_size(label.center(), layout.size + vec2(12.0, 4.0));
                                    p.fill(pill, Corner::Radius(6.0), components::fade(pal.accent, sel_a));
                                }
                                match (tex, glyph) {
                                    (Some(t), _) => draw_thumb(&mut p, icon_center, 72.0, t, thumb_a),
                                    (None, Some(g)) => draw_texture(&mut p, icon_center, 72.0, g),
                                    _ => draw_glyph(&mut p, icon_center, 64.0, e.kind, pal),
                                }
                                let label_color = pal.text().lerp(Color::white(1.0), sel_a);
                                p.text_centered(label, &layout, label_color, 1.0);
                                for (k, (_, color)) in strata_core::tags::COLORS.iter().filter(|(n, _)| marks.iter().any(|m| m == n)).enumerate() {
                                    let dot = rect(label.center().x - layout.size.x * 0.5 - 16.0 - 7.0 * k as f32, label.center().y - 5.0, 10.0, 10.0);
                                    p.fill(dot, Corner::Radius(5.0), Color::hex(*color));
                                }
                                p.text_centered(rect(res.rect.min.x, res.rect.min.y + 94.0 + layout.size.y, res.rect.width(), 16.0), &detail_l, pal.text_secondary, 1.0);
                                if let Some(code) = changes.and_then(|c| c.get(&e.name)) {
                                    let color = if *code == '?' { Color::hex(0x32D74B) } else { Color::hex(0xFF9F0A) };
                                    p.fill(rect(res.rect.max.x - 30.0, res.rect.min.y + 8.0, 12.0, 12.0), Corner::Radius(6.0), color);
                                }
                                handle(ui, &res, idx, e, &mut events);
                            }
                        });
                    }
                });
            } else {
                ui.spacing = 0.0;
                ScrollArea::new().id("list").insets(top, bottom).show_rows(ui, ROW_HEIGHT, visible.len(), |ui, range| {
                    ui.spacing = 0.0;
                    for i in range {
                        let idx = visible[i];
                        let e = &entries[idx];
                        let w = ui.available_width() - 12.0;
                        let name = truncate(&e.name, ((w - 470.0) / 7.0).max(14.0) as usize);
                        let name_l = ui.layout_text(&name, &TextStyle::new(13.0));
                        let date_l = ui.layout_text(&fs::format_date(e.modified), &TextStyle::new(12.0));
                        let size_text = if e.is_dir { String::new() } else { fs::format_size(e.size, tr.tr("o")) };
                        let size_l = ui.layout_text(&size_text, &TextStyle::new(12.0));
                        let kind_l = ui.layout_text(tr.tr(fs::kind_label(e.kind)), &TextStyle::new(12.0));
                        let res = ui.allocate_response(vec2(w, ROW_HEIGHT), Sense::Drag);
                        let is_sel = selected.contains(&e.path);
                        let tex = if lickintosh_ui::thumbs::supported(&e.path) && !e.is_dir { thumbs.as_mut().and_then(|t| t.get(&e.path)) } else { None };
                        let thumb_a = if tex.is_some() { ui.ctx.animate_bool(Id::new(("fth", &e.path)), true, Tuning::SNAP) } else { 0.0 };
                        let sel_a = ui.ctx.animate_bool(Id::new(("fsel", &e.path)), is_sel, Tuning::SNAP);
                        let hov_a = ui.ctx.animate_bool(Id::new(("fhov", &e.path)), res.hovered && !is_sel, Tuning::SNAP);
                        let glyph = if tex.is_none() { entry_icon(icons.as_deref_mut(), ui.ctx, e, places, 22.0) } else { None };
                        let mut p = ui.painter();
                        let body = res.rect.shrink2(vec2(0.0, 1.0));
                        if hov_a > 0.01 {
                            p.fill(body, Corner::Radius(8.0), Color::black(0.05 * hov_a));
                        }
                        if sel_a > 0.01 {
                            p.fill(body, Corner::Radius(8.0), components::fade(pal.selection, sel_a));
                        }
                        if Some(idx) == hover_prev {
                            p.fill(body, Corner::Radius(8.0), pal.accent.alpha(0.3));
                            p.stroke(body, Corner::Radius(8.0), 2.0, pal.accent);
                        }
                        match (tex, glyph) {
                            (Some(t), _) => draw_thumb(&mut p, vec2(res.rect.min.x + 20.0, res.rect.center().y), 22.0, t, thumb_a),
                            (None, Some(g)) => draw_texture(&mut p, vec2(res.rect.min.x + 20.0, res.rect.center().y), 22.0, g),
                            _ => draw_glyph(&mut p, vec2(res.rect.min.x + 20.0, res.rect.center().y), 18.0, e.kind, pal),
                        }
                        let text_color = pal.text();
                        p.text(vec2(res.rect.min.x + 38.0, res.rect.center().y - name_l.size.y * 0.5), &name_l, text_color);
                        let sec = pal.text_secondary;
                        p.text(vec2(res.rect.max.x - 424.0, res.rect.center().y - date_l.size.y * 0.5), &date_l, sec);
                        p.text(vec2(res.rect.max.x - 160.0 - size_l.size.x, res.rect.center().y - size_l.size.y * 0.5), &size_l, sec);
                        p.text(vec2(res.rect.max.x - 150.0, res.rect.center().y - kind_l.size.y * 0.5), &kind_l, sec);
                        handle(ui, &res, idx, e, &mut events);
                    }
                });
            }
        });
        self.cols = cols;
        let was_dragging = self.drag.is_some();
        for ev in events {
            match ev {
                Event::Clear => {
                    self.selected.clear();
                }
                Event::Press(idx) => self.press = Some((idx, 0.0)),
                Event::Drag(idx, d) => {
                    if let Some((p, dist)) = self.press.as_mut()
                        && *p == idx
                    {
                        *dist += d;
                        if *dist > 8.0 && self.drag.is_none() {
                            let path = self.entries[idx].path.clone();
                            if !self.selected.contains(&path) {
                                self.select_only(idx);
                            }
                            self.drag = Some(self.selected.iter().cloned().collect());
                        }
                    }
                }
                Event::DropHover(idx) => self.drop_hover = Some(idx),
                Event::ContextOpen(idx) => {
                    let e = &self.entries[idx];
                    if self.open_with.0 != e.path {
                        self.open_with = (e.path.clone(), if e.is_dir { Vec::new() } else { fs::open_with_apps(&e.path) });
                    }
                }
                Event::Open(idx) => self.open_entry(idx),
                Event::ContextSelect(idx) => self.select_only(idx),
                Event::Click { .. } if was_dragging => {}
                Event::Click { idx, additive, range } => {
                    if range {
                        self.select_range(idx);
                    } else if additive {
                        let p = self.entries[idx].path.clone();
                        if !self.selected.remove(&p) {
                            self.selected.insert(p);
                        }
                        self.anchor = Some(idx);
                        self.cursor = Some(idx);
                    } else {
                        self.select_only(idx);
                    }
                }
                Event::Cmd(c) => self.apply(ctx, c),
            }
        }
        if self.drag.is_some() {
            ctx.request_repaint();
            let over_pane = ctx.input.pointer.map(|p| self.pane.is_some() && p.x > f.content.max.x).unwrap_or(false);
            if ctx.input.released && !over_pane {
                let paths = self.drag.take().unwrap_or_default();
                self.press = None;
                if self.drop_hover.is_none()
                    && let Some(pi) = self.sidebar_hover
                {
                    let place = &self.places[pi];
                    if place.path == fs::trash_files_dir() {
                        for p in &paths {
                            let _ = trash::delete(p);
                        }
                    } else if !fs::is_virtual(&place.path) {
                        let dest = place.path.clone();
                        let copy = ctx.input.modifiers.command;
                        self.transfer(paths.clone(), dest, !copy);
                    }
                    self.reload();
                }
                if let Some(t) = self.drop_hover {
                    let dest = self.entries[t].path.clone();
                    let copy = ctx.input.modifiers.command;
                    self.transfer(paths, dest, !copy);
                }
            }
        } else if ctx.input.released {
            self.press = None;
        }
    }

    fn tab_bar(&mut self, ctx: &mut Context, f: chrome::Frame, pal: &Palette) {
        let n = self.tabs.len();
        if n < 2 {
            return;
        }
        let titles: Vec<String> = (0..n).map(|i| truncate(&self.tab_title(i), 22)).collect();
        let area = rect(f.content.min.x + 12.0, TOOLBAR_HEIGHT + 2.0 * INSET - 4.0, f.content.width() - 24.0, 26.0);
        match components::tab_bar(ctx, "tabbar", area, &titles, self.active, pal, self.dark) {
            Some(TabEvent::Close(i)) => self.close_tab(i),
            Some(TabEvent::Switch(i)) => self.switch_tab(i),
            None => {}
        }
    }

    fn columns_page(&mut self, ctx: &mut Context, f: chrome::Frame, pal: &Palette) {
        let tr = self.i18n.clone();
        let col_w = 230.0;
        let top = TOOLBAR_HEIGHT + 2.0 * INSET + self.tab_height();
        let current = self.col_entry();
        let preview_entry = current.clone().filter(|e| !e.is_dir);
        let n = self.columns.len();
        let bars = self.bars_height();
        let total = n as f32 * col_w + if preview_entry.is_some() { PREVIEW_COLUMN_WIDTH } else { 0.0 };
        let shift = (total - f.content.width()).max(0.0);
        let active = self.col_active;
        let accent = pal.accent;
        let mut picked: Option<(usize, usize, bool)> = None;
        let columns = &self.columns;
        let mut thumbs = self.thumbs.as_mut();
        let mut icons = self.icons.as_mut();
        let places = &self.places;
        let col_h = f.screen.height() - bars;
        let col_area = Rect { min: vec2(f.content.min.x, top), max: vec2(f.content.max.x, f.content.max.y - bars) };
        region(ctx, "columns", col_area, |ui| {
            for (ci, col) in columns.iter().enumerate() {
                let x = f.content.min.x - shift + ci as f32 * col_w;
                let area = rect(x, top, col_w, col_h - top);
                ui.in_rect(Id::new(("col", ci)), area, |ui| {
                    ui.spacing = 0.0;
                    ScrollArea::new().id("col-scroll").insets(0.0, 10.0).show_rows(ui, 24.0, col.entries.len(), |ui, range| {
                        ui.spacing = 0.0;
                        for i in range {
                            let e = &col.entries[i];
                            let name = truncate(&e.name, 24);
                            let layout = ui.layout_text(&name, &TextStyle::new(13.0));
                            let res = ui.allocate_response(vec2(col_w - 12.0, 24.0), Sense::Click);
                            let glyph = entry_icon(icons.as_deref_mut(), ui.ctx, e, places, 20.0);
                            let selected = col.sel == Some(i);
                            let hot = selected && ci == active;
                            let mut p = ui.painter();
                            let body = res.rect.shrink2(vec2(4.0, 1.0));
                            if hot {
                                p.fill(body, Corner::Radius(8.0), accent);
                            } else if selected {
                                p.fill(body, Corner::Radius(8.0), Color::black(0.1));
                            } else if res.hovered {
                                p.fill(body, Corner::Radius(8.0), Color::black(0.04));
                            }
                            match glyph {
                                Some(g) => draw_texture(&mut p, vec2(body.min.x + 16.0, res.rect.center().y), 20.0, g),
                                None => draw_glyph(&mut p, vec2(body.min.x + 16.0, res.rect.center().y), 18.0, e.kind, pal),
                            }
                            let color = if hot { Color::white(1.0) } else { pal.text() };
                            p.text(vec2(body.min.x + 32.0, res.rect.center().y - layout.size.y * 0.5), &layout, color);
                            if e.is_dir {
                                p.icon(vec2(body.max.x - 12.0, res.rect.center().y), 10.0, Icon::ChevronRight, if hot { Color::white(0.9) } else { pal.text_secondary });
                            }
                            if res.double_clicked {
                                picked = Some((ci, i, true));
                            } else if res.clicked() {
                                picked = Some((ci, i, false));
                            }
                        }
                    });
                });
                ui.painter().line(vec2(x + col_w, top), vec2(x + col_w, col_h), 1.0, Color::black(0.08));
            }
            if let Some(e) = &preview_entry {
                let x = f.content.min.x - shift + n as f32 * col_w;
                let cx = x + PREVIEW_COLUMN_WIDTH * 0.5;
                let tex = if lickintosh_ui::thumbs::supported(&e.path) && !e.is_dir { thumbs.as_mut().and_then(|t| t.get(&e.path)) } else { None };
                let name_l = ui.layout_text(&truncate(&e.name, 26), &TextStyle::new(14.0).weight(Weight::Semibold));
                let meta_l = ui.layout_text(&format!("{} · {}", tr.tr(fs::kind_label(e.kind)), fs::format_size(e.size, tr.tr("o"))), &TextStyle::new(12.0));
                let date_l = ui.layout_text(&fs::format_date(e.modified), &TextStyle::new(12.0));
                let big = if tex.is_none() { entry_icon(icons.as_deref_mut(), ui.ctx, e, places, 120.0) } else { None };
                let mut p = ui.painter();
                let c = vec2(cx, top + 90.0);
                match (tex, big) {
                    (Some(t), _) => draw_thumb(&mut p, c, 150.0, t, 1.0),
                    (None, Some(g)) => draw_texture(&mut p, c, 120.0, g),
                    _ => draw_glyph(&mut p, c, 110.0, e.kind, pal),
                }
                p.text_centered(rect(x, top + 180.0, PREVIEW_COLUMN_WIDTH, 24.0), &name_l, pal.text(), 1.0);
                p.text_centered(rect(x, top + 206.0, PREVIEW_COLUMN_WIDTH, 20.0), &meta_l, pal.text_secondary, 1.0);
                p.text_centered(rect(x, top + 228.0, PREVIEW_COLUMN_WIDTH, 20.0), &date_l, pal.text_secondary, 1.0);
            }
        });
        if let Some((ci, i, double)) = picked {
            self.col_select(ci, i);
            if double {
                self.apply(ctx, Cmd::Open);
            }
        }
    }

    fn gallery_page(&mut self, ctx: &mut Context, f: chrome::Frame, pal: &Palette) {
        let tr = self.i18n.clone();
        let vis = self.visible();
        if vis.is_empty() {
            components::empty_state(ctx, "empty-gallery", f.content, tr.tr("Dossier vide"));
            return;
        }
        let top = TOOLBAR_HEIGHT + 2.0 * INSET + self.tab_height();
        let bars = self.bars_height();
        let cur = self.cursor.filter(|c| vis.contains(c)).unwrap_or(vis[0]);
        if self.cursor != Some(cur) || self.selected.len() != 1 {
            self.select_only(cur);
        }
        let entry = self.entries[cur].clone();
        if !entry.is_dir && lickintosh_ui::thumbs::supported(&entry.path)
            && let Some(t) = self.thumbs.as_mut()
        {
            t.open_preview(ctx, &entry.path);
        }
        let preview = if !entry.is_dir && lickintosh_ui::thumbs::supported(&entry.path) { self.thumbs.as_ref().and_then(|t| t.preview()) } else { None };
        let strip_h = 104.0;
        let area = rect(f.content.min.x + INSET, top, f.content.width() - 2.0 * INSET, f.screen.height() - top - strip_h - bars - 40.0);
        let strip_y = f.screen.height() - bars - strip_h;
        let pos = vis.iter().position(|&i| i == cur).unwrap_or(0);
        let cell = 88.0;
        let per = (((f.content.width() - 24.0) / cell) as usize).max(1);
        let start = pos.saturating_sub(per / 2).min(vis.len().saturating_sub(per));
        let end = (start + per).min(vis.len());
        let meta = format!("{} · {}", tr.tr(fs::kind_label(entry.kind)), if entry.is_dir { String::new() } else { fs::format_size(entry.size, tr.tr("o")) });
        let mut picked = None;
        let mut opened = None;
        let entries = &self.entries;
        let mut thumbs = self.thumbs.as_mut();
        let mut icons = self.icons.as_mut();
        let places = &self.places;
        region(ctx, "gallery", f.content, |ui| {
            let name_l = ui.layout_text(&truncate(&entry.name, 60), &TextStyle::new(14.0).weight(Weight::Semibold));
            let meta_l = ui.layout_text(&meta, &TextStyle::new(12.0));
            let big = if preview.is_none() { entry_icon(icons.as_deref_mut(), ui.ctx, &entry, places, 200.0) } else { None };
            {
                let mut p = ui.painter();
                match preview {
                    Some(tex) => {
                        let scale = (area.width() / tex.width as f32).min(area.height() / tex.height as f32).min(1.0);
                        let r = Rect::from_center_size(area.center(), vec2(tex.width as f32 * scale, tex.height as f32 * scale));
                        p.image(r, Corner::Radius(10.0), tex.id, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
                    }
                    None => match big {
                        Some(g) => draw_texture(&mut p, area.center(), 190.0, g),
                        None => draw_glyph(&mut p, area.center(), 180.0, entry.kind, pal),
                    },
                }
                p.text_centered(rect(area.min.x, area.max.y + 2.0, area.width(), 22.0), &name_l, pal.text(), 1.0);
                p.text_centered(rect(area.min.x, area.max.y + 22.0, area.width(), 18.0), &meta_l, pal.text_secondary, 1.0);
            }
            let total = (end - start) as f32 * cell;
            let x0 = f.content.min.x + (f.content.width() - total) * 0.5;
            for (k, &idx) in vis[start..end].iter().enumerate() {
                let e = &entries[idx];
                let r = rect(x0 + k as f32 * cell, strip_y + 12.0, cell - 6.0, 78.0);
                let res = ui.interact(Id::new(("gal", k)), r, Sense::Click);
                let tex = if lickintosh_ui::thumbs::supported(&e.path) && !e.is_dir { thumbs.as_mut().and_then(|t| t.get(&e.path)) } else { None };
                let small = if tex.is_none() { entry_icon(icons.as_deref_mut(), ui.ctx, e, places, 60.0) } else { None };
                let mut p = ui.painter();
                if idx == cur {
                    p.fill(r.expand(3.0), Corner::Radius(12.0), pal.selection);
                    p.stroke(r.expand(3.0), Corner::Radius(12.0), 2.0, pal.accent);
                } else if res.hovered {
                    p.fill(r.expand(3.0), Corner::Radius(12.0), Color::black(0.05));
                }
                match (tex, small) {
                    (Some(t), _) => draw_thumb(&mut p, r.center(), 68.0, t, 1.0),
                    (None, Some(g)) => draw_texture(&mut p, r.center(), 64.0, g),
                    _ => draw_glyph(&mut p, r.center(), 52.0, e.kind, pal),
                }
                if res.double_clicked {
                    opened = Some(idx);
                } else if res.clicked() {
                    picked = Some(idx);
                }
            }
        });
        if let Some(i) = picked {
            self.select_only(i);
        }
        if let Some(i) = opened {
            self.open_entry(i);
        }
    }

    fn inspector_panel(&mut self, ctx: &mut Context, f: chrome::Frame, pal: &Palette) {
        if !self.inspector {
            return;
        }
        let tr = self.i18n.clone();
        let area = rect(f.content.max.x, TOOLBAR_HEIGHT + 2.0 * INSET, INSPECTOR_WIDTH - INSET, f.screen.height() - TOOLBAR_HEIGHT - 3.0 * INSET);
        let entry = self.current_entry();
        let tex = entry.as_ref().filter(|e| !e.is_dir && lickintosh_ui::thumbs::supported(&e.path)).and_then(|e| self.thumbs.as_mut().and_then(|t| t.get(&e.path)));
        let glyph = match &entry {
            Some(e) if tex.is_none() => entry_icon(self.icons.as_mut(), ctx, e, &self.places, 128.0),
            _ => None,
        };
        let mut rows: Vec<(String, String)> = Vec::new();
        let mut permissions = String::new();
        let mut tags = Vec::new();
        if let Some(e) = &entry {
            if self.inspector_apps.0 != e.path {
                self.inspector_apps = (e.path.clone(), if e.is_dir { Vec::new() } else { fs::open_with_apps(&e.path) });
            }
            tags = strata_core::tags::read(&e.path);
            rows.push((tr.tr("Type").to_string(), tr.tr(fs::kind_label(e.kind)).to_string()));
            if !e.is_dir {
                rows.push((tr.tr("Taille").to_string(), fs::format_size(e.size, tr.tr("o"))));
            }
            if let Ok(meta) = std::fs::metadata(&e.path) {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(created) = meta.created() {
                    rows.push((tr.tr("Création").to_string(), fs::format_date(Some(created))));
                }
                permissions = fs::permission_text(meta.permissions().mode());
            }
            rows.push((tr.tr("Date de modification").to_string(), fs::format_date(e.modified)));
            rows.push((tr.tr("Emplacement").to_string(), e.path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()));
            if e.kind == Kind::Image
                && let Some((w, h)) = lickintosh_ui::thumbs::dimensions(&e.path)
            {
                rows.push((tr.tr("Dimensions").to_string(), format!("{w} × {h}")));
            }
        }
        let apps = self.inspector_apps.1.clone();
        let mut toggled = None;
        let mut launch = None;
        region(ctx, "inspector", area, |ui| {
            ui.painter().line(vec2(area.min.x, area.min.y), vec2(area.min.x, area.max.y), 1.0, Color::black(0.1));
            let Some(e) = &entry else {
                let empty = ui.layout_text(tr.tr("Aucune sélection"), &TextStyle::new(13.0));
                ui.painter().text_centered(area, &empty, pal.text_secondary, 1.0);
                return;
            };
            ui.in_rect(Id::new("inspector-body"), area.shrink2(vec2(12.0, 0.0)), |ui| {
                ui.spacing = 0.0;
                ScrollArea::new().id("inspector-scroll").show(ui, |ui| {
                    let w = ui.available_width();
                    let preview = ui.allocate(vec2(w, 230.0));
                    let title = ui.layout_text(&truncate(&e.name, 32), &TextStyle::new(13.0).weight(Weight::Semibold));
                    {
                        let mut p = ui.painter();
                        p.fill(preview, Corner::Radius(10.0), Color::black(0.04));
                        match (tex, glyph) {
                            (Some(t), _) => draw_thumb(&mut p, preview.center(), 200.0, t, 1.0),
                            (None, Some(g)) => draw_texture(&mut p, preview.center(), 128.0, g),
                            _ => draw_glyph(&mut p, preview.center(), 110.0, e.kind, pal),
                        }
                    }
                    let r = ui.allocate(vec2(w, 30.0));
                    ui.painter().text_centered(r, &title, pal.text(), 1.0);
                    let heading = |ui: &mut Ui, text: &str| {
                        let layout = ui.layout_text(text, &TextStyle::new(13.0).weight(Weight::Semibold));
                        let r = ui.allocate(vec2(w, 32.0));
                        let mut p = ui.painter();
                        p.line(vec2(r.min.x, r.min.y + 4.0), vec2(r.max.x, r.min.y + 4.0), 1.0, Color::black(0.1));
                        p.text(vec2(r.min.x, r.min.y + 12.0), &layout, pal.text());
                    };
                    let line = |ui: &mut Ui, key: &str, value: &str| {
                        let k = ui.layout_text(key, &TextStyle::new(12.0));
                        let v = ui.layout_text(&lickintosh_ui::format::truncate_middle(value, 24), &TextStyle::new(12.0));
                        let r = ui.allocate(vec2(w, 20.0));
                        let mut p = ui.painter();
                        p.text(vec2(r.min.x, r.min.y + 2.0), &k, pal.text_secondary);
                        p.text(vec2(r.max.x - v.size.x, r.min.y + 2.0), &v, pal.text());
                    };
                    heading(ui, tr.tr("Informations"));
                    for (k, v) in &rows {
                        line(ui, k, v);
                    }
                    heading(ui, tr.tr("Étiquettes"));
                    let row = ui.allocate(vec2(w, 24.0));
                    for (i, (name, color)) in strata_core::tags::COLORS.iter().enumerate() {
                        let dot = rect(row.min.x + 24.0 * i as f32, row.min.y + 4.0, 14.0, 14.0);
                        let res = ui.interact(Id::new(("inspector-tag", i)), dot.expand(4.0), Sense::Click);
                        let mut p = ui.painter();
                        if tags.iter().any(|t| t == name) {
                            p.stroke(dot.expand(3.0), Corner::Radius(10.0), 1.5, Color::hex(*color));
                        }
                        p.fill(dot, Corner::Radius(7.0), Color::hex(*color));
                        if res.clicked() {
                            toggled = Some(*name);
                        }
                    }
                    if !apps.is_empty() {
                        heading(ui, tr.tr("Ouvrir avec"));
                        for (i, (name, _)) in apps.iter().enumerate() {
                            let layout = ui.layout_text(name, &TextStyle::new(12.0));
                            let r = ui.allocate(vec2(w, 22.0));
                            let res = ui.interact(Id::new(("inspector-app", i)), r, Sense::Click);
                            let mut p = ui.painter();
                            if res.hovered {
                                p.fill(r, Corner::Radius(6.0), Color::black(0.05));
                            }
                            p.text(vec2(r.min.x + 4.0, r.min.y + 3.0), &layout, pal.text());
                            if res.clicked() {
                                launch = Some(i);
                            }
                        }
                    }
                    heading(ui, tr.tr("Partage et permissions"));
                    line(ui, tr.tr("Permissions"), &permissions);
                });
            });
        });
        if let Some(e) = &entry {
            if let Some(tag) = toggled {
                let _ = strata_core::tags::toggle(&e.path, tag);
                self.tags.remove(&e.path);
            }
            if let Some((_, id)) = launch.and_then(|i| self.inspector_apps.1.get(i)) {
                fs::launch_with(id, &e.path);
            }
        }
    }


    fn transfer(&mut self, sources: Vec<PathBuf>, target: PathBuf, moving: bool) {
        let clashes = sources
            .iter()
            .filter(|s| s.parent() != Some(target.as_path()))
            .filter(|s| s.file_name().map(|n| target.join(n).symlink_metadata().is_ok()).unwrap_or(false))
            .count();
        if clashes > 0 {
            self.conflict = Some((sources, target, moving, clashes));
            return;
        }
        self.start_transfer(sources, target, moving);
    }

    fn conflict_dialog(&mut self, ctx: &mut Context) {
        let Some((sources, target, moving, clashes)) = self.conflict.take() else { return };
        let tr = self.i18n.clone();
        let mut open = true;
        let message = format!("{clashes} {}", tr.tr("élément(s) portent déjà le même nom dans la destination."));
        let buttons = [tr.tr("Annuler"), tr.tr("Ignorer"), tr.tr("Remplacer"), tr.tr("Garder les deux")];
        let picked = alert(ctx, Id::new("conflict"), &mut open, tr.tr("Conflit"), &message, &buttons);
        let exists = |s: &PathBuf| s.parent() != Some(target.as_path()) && s.file_name().map(|n| target.join(n).symlink_metadata().is_ok()).unwrap_or(false);
        match picked {
            Some(1) => {
                let rest = sources.iter().filter(|s| !exists(s)).cloned().collect();
                self.start_transfer(rest, target, moving);
            }
            Some(2) => {
                let failed = sources.iter().filter(|s| exists(s)).filter_map(|s| s.file_name()).any(|n| trash::delete(target.join(n)).is_err());
                if failed {
                    self.notice = Some(tr.tr("Impossible de mettre l'ancien fichier à la corbeille").to_string());
                } else {
                    self.start_transfer(sources, target, moving);
                }
            }
            Some(3) => self.start_transfer(sources, target, moving),
            Some(_) => {}
            None if open => self.conflict = Some((sources, target, moving, clashes)),
            None => {}
        }
    }

    fn start_transfer(&mut self, sources: Vec<PathBuf>, target: PathBuf, moving: bool) {
        let suffix = self.i18n.tr("copie").to_string();
        self.transfers.push(Transfer::start(sources, target, moving, suffix, self.waker.clone()));
    }

    fn pump_jobs(&mut self) {
        let mut finished = Vec::new();
        self.transfers.retain(|t| match t.done.try_recv() {
            Ok(outcome) => {
                finished.push((t.target.clone(), outcome));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
        });
        for (target, outcome) in finished {
            if !outcome.errors.is_empty() {
                self.notice = Some(format!("{} : {}", self.i18n.tr("Échec du transfert"), outcome.errors.join(", ")));
            }
            self.reload();
            if let Some(p) = self.pane.as_mut() {
                p.reload(self.show_hidden);
            }
            if target == self.cwd {
                self.select_paths(outcome.created);
            }
        }
        if let Some(state) = self.repo_job.as_ref().and_then(|r| r.try_recv().ok()) {
            self.repo_job = None;
            if state.dir == self.cwd {
                self.repo = Some(state);
            }
        }
        if let Some(result) = self.mounting.as_ref().and_then(|r| r.try_recv().ok()) {
            self.mounting = None;
            match result {
                Ok(()) => self.refresh_places(),
                Err(e) => self.notice = Some(e),
            }
        }
        if let Some(result) = self.unpacking.as_ref().and_then(|r| r.try_recv().ok()) {
            self.unpacking = None;
            match result {
                Some(dir) => self.navigate(dir),
                None => self.notice = Some(self.i18n.tr("Impossible d'ouvrir cette archive").to_string()),
            }
        }
    }

    fn job_panels(&mut self, ctx: &mut Context, f: chrome::Frame) {
        let mut y = f.screen.max.y - 76.0 - self.bars_height();
        let x = f.screen.max.x - 292.0;
        for (i, t) in self.transfers.iter().enumerate().take(4) {
            let id = ["transfer-0", "transfer-1", "transfer-2", "transfer-3"][i];
            let paused = t.progress.paused.load(std::sync::atomic::Ordering::Relaxed);
            match components::progress_panel(ctx, id, rect(x, y, 280.0, 52.0), &t.label, t.progress.fraction(), paused) {
                components::ProgressAction::Cancel => t.progress.cancelled.store(true, std::sync::atomic::Ordering::Relaxed),
                components::ProgressAction::Toggle => t.progress.paused.store(!paused, std::sync::atomic::Ordering::Relaxed),
                components::ProgressAction::None => {}
            }
            y -= 60.0;
        }
        if !self.transfers.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
        if let Some(text) = self.notice.clone() {
            let mut open = true;
            alert(ctx, Id::new("notice"), &mut open, self.i18n.tr("Finder"), &text, &["OK"]);
            if !open {
                self.notice = None;
            }
        }
        if let Some(mut st) = self.server.take() {
            let tr = self.i18n.clone();
            let labels = PromptLabels {
                title: tr.tr("Se connecter au serveur"),
                hint: "sftp://user@host/path",
                error: tr.tr("Adresse invalide"),
                ok: tr.tr("Se connecter"),
                cancel: tr.tr("Annuler"),
            };
            match components::text_prompt(ctx, "server", &mut st, &labels) {
                PromptResult::Cancel => {}
                PromptResult::Open => self.server = Some(st),
                PromptResult::Commit => {
                    let uri = st.value.trim().to_string();
                    if uri.contains("://") {
                        self.mounting = Some(jobs::spawn(self.waker.clone(), move || fs::mount_server(&uri)));
                    } else {
                        st.error = true;
                        self.server = Some(st);
                    }
                }
            }
        }
    }

    fn second_pane(&mut self, ctx: &mut Context, area: Rect, pal: &Palette) {
        let tr = self.i18n.clone();
        let Some(pane) = self.pane.as_mut() else { return };
        let top = TOOLBAR_HEIGHT + 2.0 * INSET;
        let dropping = self.drag.is_some() && ctx.input.released && ctx.input.pointer.map(|p| area.contains(p)).unwrap_or(false);
        let event = pane.show(ctx, area, top, pal, [tr.tr("← Copier"), tr.tr("← Déplacer")]);
        let target = pane.cwd.clone();
        match event {
            PaneEvent::None => {}
            PaneEvent::Up => {
                if let Some(parent) = pane.cwd.parent() {
                    pane.cwd = parent.to_path_buf();
                    pane.reload(self.show_hidden);
                }
            }
            PaneEvent::Select(i) => pane.selected = Some(i),
            PaneEvent::Open(i) => {
                if let Some(e) = pane.entries.get(i).cloned() {
                    if e.is_dir {
                        pane.cwd = e.path;
                        pane.reload(self.show_hidden);
                    } else {
                        fs::open(&e.path);
                    }
                }
            }
            PaneEvent::Transfer { moving } => {
                if let Some(source) = pane.selection()
                    && !fs::is_virtual(&self.cwd)
                {
                    let cwd = self.cwd.clone();
                    self.transfer(vec![source], cwd, moving);
                }
            }
        }
        if dropping && let Some(paths) = self.drag.take() {
            let copy = ctx.input.modifiers.command;
            self.press = None;
            self.transfer(paths, target, !copy);
        }
    }

    fn delete_dialog(&mut self, ctx: &mut Context) {
        let tr = self.i18n.clone();
        let buttons = [tr.tr("Annuler"), tr.tr("Supprimer")];
        let message = format!("{} {}", self.selected.len(), tr.tr("élément(s) seront supprimés définitivement."));
        if alert(ctx, Id::new("delete-now"), &mut self.confirm_delete, tr.tr("Supprimer immédiatement…"), &message, &buttons) == Some(1) {
            let chosen: Vec<PathBuf> = self.selected.iter().cloned().collect();
            if let Ok(items) = trash::os_limited::list() {
                let _ = trash::os_limited::purge_all(items.into_iter().filter(|it| chosen.iter().any(|p| fs::trashed_as(&it.id, p))));
            }
            self.reload();
        }
    }

    fn launcher_folders(&self) -> Vec<PathBuf> {
        let mut ranked: Vec<(&PathBuf, u64)> = self.visits.iter().map(|(p, n)| (p, *n)).collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        let mut out: Vec<PathBuf> = ranked.into_iter().map(|(p, _)| p.clone()).collect();
        out.extend(self.places.iter().filter(|p| !fs::is_virtual(&p.path)).map(|p| p.path.clone()));
        out.extend(self.entries.iter().filter(|e| e.is_dir).map(|e| e.path.clone()));
        let mut seen = HashSet::new();
        out.retain(|p| p.is_dir() && seen.insert(p.clone()));
        out
    }

    fn launcher_ui(&mut self, ctx: &mut Context, pal: &Palette) {
        let Some(mut launcher) = self.launcher.take() else { return };
        let tr = self.i18n.clone();
        let list = [
            ("Nouveau dossier", "Ctrl Maj N", Cmd::NewFolder),
            ("Nouvel onglet", "Ctrl T", Cmd::NewTab),
            ("Aller au dossier", "Ctrl Maj G", Cmd::GoTo),
            ("Double vue", "Ctrl Maj D", Cmd::Split),
            ("Ouvrir un terminal ici", "", Cmd::Terminal),
            ("Nouveau fichier", "", Cmd::NewFile),
            ("Afficher les fichiers cachés", "Ctrl Maj .", Cmd::ToggleHidden),
            ("Lire les informations", "Ctrl I", Cmd::Info),
            ("Se connecter au serveur", "Ctrl Maj K", Cmd::Connect),
            ("Copier le chemin", "", Cmd::CopyFolderPath),
        ];
        let commands: Vec<(String, String)> = list.iter().map(|(l, s, _)| (tr.tr(l).to_string(), s.to_string())).collect();
        match launcher.show(ctx, pal, &commands, tr.tr("Aller à un dossier ou lancer une commande…")) {
            LauncherEvent::Open => self.launcher = Some(launcher),
            LauncherEvent::Closed => {
                ctx.set_focus(None);
            }
            LauncherEvent::Folder(p) => {
                ctx.set_focus(None);
                self.navigate(p);
            }
            LauncherEvent::Command(i) => {
                ctx.set_focus(None);
                if let Some((_, _, cmd)) = list.get(i) {
                    self.apply(ctx, *cmd);
                }
            }
        }
    }

    fn drag_badge(&mut self, ctx: &mut Context) {
        let Some(paths) = &self.drag else { return };
        let Some(p) = ctx.input.pointer else { return };
        let first = paths.first().and_then(|p| p.file_name()).map(|n| truncate(&n.to_string_lossy(), 22)).unwrap_or_default();
        let text = if paths.len() > 1 { format!("{first} +{}", paths.len() - 1) } else { first };
        Panel::new("drag-badge", rect(p.x + 14.0, p.y + 14.0, 190.0, 34.0)).corner(Corner::Capsule).padding(8.0).show(ctx, |ui| {
            ui.label(&text);
        });
    }

    fn header(&mut self, ctx: &mut Context, f: chrome::Frame, pal: &Palette) {
        if self.view != 1 || self.entries.is_empty() || self.error.is_some() {
            return;
        }
        let tr = self.i18n.clone();
        let x0 = f.content.min.x + INSET;
        let w = f.content.width() - 2.0 * INSET - 12.0;
        let y = TOOLBAR_HEIGHT + 2.0 * INSET - 6.0 + self.tab_height();
        let bar = rect(x0, y, w, HEADER_HEIGHT);
        let columns = [
            HeaderColumn { label: tr.tr("Nom"), x: x0 + 38.0 },
            HeaderColumn { label: tr.tr("Date de modification"), x: x0 + w - 424.0 },
            HeaderColumn { label: tr.tr("Taille"), x: x0 + w - 190.0 },
            HeaderColumn { label: tr.tr("Type"), x: x0 + w - 150.0 },
        ];
        if let Some(col) = components::sortable_header(ctx, "list-header", bar, &columns, self.sort_col, self.sort_asc, pal) {
            if self.sort_col == col {
                self.sort_asc = !self.sort_asc;
            } else {
                self.sort_col = col;
                self.sort_asc = true;
            }
            let keep: Vec<PathBuf> = self.selected.iter().cloned().collect();
            self.reload();
            self.select_paths(keep);
        }
    }

    fn quick_look(&mut self, ctx: &mut Context, pal: &Palette) {
        let tr = self.i18n.clone();
        let target = self.current_entry();
        let Some(entry) = target else {
            self.quick = false;
            if let Some(t) = self.thumbs.as_mut() {
                t.close_preview(ctx);
            }
            return;
        };
        if self.quick && self.quick_path.as_ref() != Some(&entry.path) {
            self.quick_path = Some(entry.path.clone());
            self.quick_text = None;
            if !entry.is_dir && lickintosh_ui::thumbs::supported(&entry.path) {
                if let Some(t) = self.thumbs.as_mut() {
                    t.open_preview(ctx, &entry.path);
                }
            } else if let Some(t) = self.thumbs.as_mut() {
                t.close_preview(ctx);
            }
            if entry.kind == Kind::Text
                && let Ok(bytes) = std::fs::read(&entry.path)
            {
                let head = &bytes[..bytes.len().min(6000)];
                self.quick_text = Some(String::from_utf8_lossy(head).to_string());
            }
        }
        let mut open = self.quick;
        let preview = self.thumbs.as_ref().and_then(|t| t.preview());
        let text = self.quick_text.clone();
        modal(ctx, Id::new("quicklook"), &mut open, 640.0, |ui| {
            ui.heading(&truncate(&entry.name, 48));
            let meta = format!("{} · {} · {}", tr.tr(fs::kind_label(entry.kind)), if entry.is_dir { String::new() } else { fs::format_size(entry.size, tr.tr("o")) }, fs::format_date(entry.modified));
            ui.secondary(&meta);
            ui.space(10.0);
            let area = ui.allocate(vec2(ui.available_width(), 380.0));
            let extension = entry.path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let code = lickintosh_ui::highlight::is_code(&extension);
            let layouts: Vec<Vec<_>> = match (&text, preview) {
                (Some(t), None) => t
                    .lines()
                    .take(22)
                    .map(|l| {
                        let line = truncate(&l.replace('\t', "    "), 78);
                        let spans = if code { lickintosh_ui::highlight::spans(&line, &extension) } else { vec![(Token::Plain, line)] };
                        spans.into_iter().map(|(k, s)| (k, ui.layout_text(&s, &TextStyle::new(12.0).mono()))).collect()
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let mut p = ui.painter();
            match (preview, &text) {
                (Some(tex), _) => {
                    let scale = (area.width() / tex.width as f32).min(area.height() / tex.height as f32).min(1.0);
                    let r = Rect::from_center_size(area.center(), vec2(tex.width as f32 * scale, tex.height as f32 * scale));
                    p.image(r, Corner::Radius(10.0), tex.id, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
                }
                (None, Some(_)) => {
                    p.fill(area, Corner::Radius(10.0), Color::black(0.04));
                    for (i, line) in layouts.iter().enumerate() {
                        let mut x = area.min.x + 14.0;
                        for (kind, l) in line {
                            let color = match kind {
                                Token::Plain => pal.text(),
                                Token::Keyword => Color::hex(0xD1378E),
                                Token::Text => Color::hex(0xD9534F),
                                Token::Comment => pal.text_secondary,
                                Token::Number => Color::hex(0x2F7BD9),
                            };
                            p.text(vec2(x, area.min.y + 10.0 + i as f32 * 16.0), l, color);
                            x += l.size.x;
                        }
                    }
                }
                _ => draw_glyph(&mut p, area.center(), 150.0, entry.kind, pal),
            }
        });
        if !open {
            self.quick = false;
            self.quick_path = None;
            if let Some(t) = self.thumbs.as_mut() {
                t.close_preview(ctx);
            }
        }
    }

    fn confirm_dialog(&mut self, ctx: &mut Context) {
        let tr = self.i18n.clone();
        let buttons = [tr.tr("Annuler"), tr.tr("Vider la corbeille")];
        let picked = alert(ctx, Id::new("empty-trash"), &mut self.confirm_empty, tr.tr("Vider la corbeille"), tr.tr("Les éléments seront supprimés définitivement."), &buttons);
        if picked == Some(1) {
            if let Ok(items) = trash::os_limited::list() {
                let _ = trash::os_limited::purge_all(items);
            }
            self.reload();
        }
    }

    fn rename_dialog(&mut self, ctx: &mut Context) {
        let Some(mut st) = self.rename.take() else { return };
        let tr = self.i18n.clone();
        let labels = PromptLabels {
            title: tr.tr("Renommer"),
            hint: tr.tr("Nouveau nom"),
            error: tr.tr("Ce nom existe déjà"),
            ok: tr.tr("Valider"),
            cancel: tr.tr("Annuler"),
        };
        match components::text_prompt(ctx, "rename", &mut st.prompt, &labels) {
            PromptResult::Cancel => {}
            PromptResult::Open => self.rename = Some(st),
            PromptResult::Commit => {
                let name = st.prompt.value.trim().to_string();
                if !name.is_empty() && !name.contains('/') {
                    match fs::rename(&st.path, &name) {
                        Ok(newp) => {
                            self.reload();
                            self.select_paths(vec![newp]);
                            return;
                        }
                        Err(_) => st.prompt.error = true,
                    }
                }
                self.rename = Some(st);
            }
        }
    }

    fn sidebar(&mut self, ctx: &mut Context, f: chrome::Frame) {
        let tr = self.i18n.clone();
        let tree = self.sidebar_tree;
        let mut tree_rows = Vec::new();
        let mut tree_paths = Vec::new();
        if tree {
            let root = fs::home();
            self.collect_tree(&root, 0, &mut tree_rows, &mut tree_paths);
        }
        let pal = palette(self.dark);
        let mut items: Vec<SidebarItem> = Vec::new();
        let mut map: Vec<Option<usize>> = Vec::new();
        let sections = [(fs::FAVORITES, "Favoris"), (fs::FREQUENT, "Fréquents"), (fs::INSIGHTS, "Analyses"), (fs::LOCATIONS, "Emplacements"), (fs::SERVERS, "Serveurs"), (fs::TAGS, "Étiquettes")];
        for (section, title) in sections {
            if !self.places.iter().any(|p| p.section == section) {
                continue;
            }
            items.push(SidebarItem::Header(tr.tr(title)));
            map.push(None);
            for (i, p) in self.places.iter().enumerate().filter(|(_, p)| p.section == section) {
                let color = strata_core::tags::COLORS.iter().find(|(n, _)| section == fs::TAGS && *n == p.label).map(|(_, c)| Color::hex(*c));
                let icon = match (color, self.icons.as_mut().and_then(|t| t.symbolic(ctx, p.symbolic, 18.0))) {
                    (Some(c), _) => SidebarIcon::Dot(c),
                    (None, Some(t)) => SidebarIcon::Texture(t),
                    (None, None) => SidebarIcon::Builtin(p.icon),
                };
                let label = if p.translate { tr.tr(&p.label) } else { p.label.as_str() };
                items.push(SidebarItem::Row { icon, label, ejectable: p.ejectable });
                map.push(Some(i));
            }
        }
        let selected = map.iter().position(|m| *m == Some(self.place));
        let labels = [tr.tr("Fermer"), tr.tr("Réduire"), tr.tr("Agrandir")];
        let mut light = None;
        let mut out = components::SidebarOut::default();
        let origin = vec2(f.sidebar.min.x + 20.0, f.sidebar.min.y + 20.0);
        let mut tree_event = None;
        let mut hide = false;
        let mut set_tree = None;
        let footer = tr.tr("Options").to_string();
        let mut menu_clicked = false;
        chrome::sidebar(ctx, "sidebar", f.sidebar, |ui| {
            light = chrome::traffic_lights(ui, origin, labels);
            let top = f.sidebar.min.y + 14.0;
            hide = components::plain_button(ui, "hide-sidebar", rect(f.sidebar.min.x + 88.0, top, 28.0, 24.0), Glyph::Sidebar, false);
            if components::plain_button(ui, "mode-places", rect(f.sidebar.min.x + 122.0, top, 28.0, 24.0), Icon::Star, !tree) {
                set_tree = Some(false);
            }
            if components::plain_button(ui, "mode-tree", rect(f.sidebar.min.x + 152.0, top, 28.0, 24.0), Icon::Layers, tree) {
                set_tree = Some(true);
            }
            let list = Rect { min: vec2(f.sidebar.min.x + 10.0, top + 34.0), max: vec2(f.sidebar.max.x - 10.0, f.sidebar.max.y - 42.0) };
            ui.in_rect(Id::new("sidebar-scroll"), list, |ui| {
                ui.spacing = 0.0;
                ScrollArea::new().id("places").show(ui, |ui| {
                    if tree {
                        tree_event = components::tree_list(ui, &tree_rows);
                    } else {
                        out = components::sidebar_list(ui, selected, &items, pal.text_secondary);
                    }
                });
            });
            let foot = rect(f.sidebar.min.x + 10.0, f.sidebar.max.y - 36.0, f.sidebar.width() - 20.0, 28.0);
            let res = ui.interact(Id::new("sidebar-options"), foot, Sense::Click);
            let layout = ui.layout_text(&footer, &TextStyle::new(12.0));
            let soft = ui.surface.fill_color();
            let mut p = ui.painter();
            if res.hovered {
                p.fill(foot, Corner::Radius(8.0), soft);
            }
            p.icon(vec2(foot.min.x + 16.0, foot.center().y), 13.0, Icon::Gear, pal.text_secondary);
            p.text(vec2(foot.min.x + 30.0, foot.center().y - layout.size.y * 0.5), &layout, pal.text_secondary);
            menu_clicked = res.clicked();
        });
        if hide {
            self.sidebar_visible = false;
        }
        if let Some(t) = set_tree {
            self.sidebar_tree = t;
        }
        match tree_event {
            Some(TreeEvent::Toggle(i)) => {
                let p = tree_paths[i].clone();
                if !self.tree_open.remove(&p) {
                    self.tree_open.insert(p);
                }
            }
            Some(TreeEvent::Open(i)) => {
                let p = tree_paths[i].clone();
                self.tree_open.insert(p.clone());
                self.navigate(p);
            }
            None => {}
        }
        self.options_menu(ctx, menu_clicked, rect(f.sidebar.min.x + 10.0, f.sidebar.max.y - 36.0, f.sidebar.width() - 20.0, 28.0));
        self.sidebar_hover = out.hovered.and_then(|i| map[i]);
        if let Some(i) = light {
            chrome::window_action(ctx, i);
        }
        if let Some(pi) = out.eject.and_then(|i| map[i]) {
            fs::eject(&self.places[pi].path);
        } else if let Some(pi) = out.clicked.and_then(|i| map[i]) {
            self.place = pi;
            let path = self.places[pi].path.clone();
            self.navigate(path);
        }
    }

    fn collect_tree(&mut self, dir: &std::path::Path, depth: usize, rows: &mut Vec<TreeRow>, paths: &mut Vec<PathBuf>) {
        let hidden = self.show_hidden;
        let children = self
            .tree_cache
            .entry(dir.to_path_buf())
            .or_insert_with(|| fs::read_dir(dir, hidden).map(|e| e.into_iter().filter(|e| e.is_dir).map(|e| e.path).collect()).unwrap_or_default())
            .clone();
        for child in children {
            if rows.len() >= 400 {
                return;
            }
            let expanded = self.tree_open.contains(&child);
            let label = child.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            rows.push(TreeRow { depth, label, expanded, selected: child == self.cwd });
            paths.push(child.clone());
            if expanded && depth < 8 {
                self.collect_tree(&child, depth + 1, rows, paths);
            }
        }
    }

    fn options_menu(&mut self, ctx: &mut Context, clicked: bool, anchor: Rect) {
        let tr = self.i18n.clone();
        let hidden = self.show_hidden;
        let (sort_col, path_bar, status_bar) = (self.sort_col, self.show_path_bar, self.show_status_bar);
        let mut action = 0usize;
        components::popup_menu(ctx, "options", clicked, anchor, |ui| {
            if ui.add(MenuItem::new(tr.tr("Nouvel onglet")).icon(Icon::Plus).shortcut("Ctrl T")).clicked() {
                action = 1;
            }
            ui.separator();
            for (i, key) in ["Nom", "Date de modification", "Taille", "Type"].iter().enumerate() {
                if ui.add(MenuItem::new(tr.tr(key)).checked(sort_col == i)).clicked() {
                    action = 10 + i;
                }
            }
            ui.separator();
            if ui.add(MenuItem::new(tr.tr("Afficher les fichiers cachés")).checked(hidden)).clicked() {
                action = 2;
            }
            if ui.add(MenuItem::new(tr.tr("Afficher la barre des chemins")).checked(path_bar)).clicked() {
                action = 3;
            }
            if ui.add(MenuItem::new(tr.tr("Afficher la barre d'état")).checked(status_bar)).clicked() {
                action = 4;
            }
            if ui.add(MenuItem::new(tr.tr("Aller au dossier")).shortcut("Ctrl Maj G")).clicked() {
                action = 5;
            }
            action != 0
        });
        match action {
            1 => self.new_tab(),
            2 => {
                self.show_hidden = !self.show_hidden;
                self.reload();
            }
            3 => self.show_path_bar = !self.show_path_bar,
            4 => self.show_status_bar = !self.show_status_bar,
            5 => self.goto = Some(TextPrompt::new(self.cwd.to_string_lossy().to_string())),
            10..=13 => {
                let col = action - 10;
                if self.sort_col == col {
                    self.sort_asc = !self.sort_asc;
                } else {
                    self.sort_col = col;
                    self.sort_asc = true;
                }
                let keep: Vec<PathBuf> = self.selected.iter().cloned().collect();
                self.reload();
                self.select_paths(keep);
            }
            _ => {}
        }
    }

    fn toolbar(&mut self, ctx: &mut Context, f: chrome::Frame) {
        let tr = self.i18n.clone();
        let y = f.toolbar_y;
        let mut left = f.content.min.x + 8.0;
        if !self.sidebar_visible {
            if components::icon_capsule(ctx, "show-sidebar", rect(left, y, 40.0, 40.0), Glyph::Sidebar) {
                self.sidebar_visible = true;
            }
            left += 48.0;
        }
        let (back, forward) = components::nav_buttons(ctx, "nav", vec2(left, y), self.position > 0, self.position + 1 < self.history.len());
        if back {
            self.step(true);
        }
        if forward {
            self.step(false);
        }
        let right = f.screen.max.x - 10.0;
        let inspector_x = right - 40.0;
        if components::icon_capsule(ctx, "inspector-button", rect(inspector_x, y, 40.0, 40.0), Icon::Info) {
            self.inspector = !self.inspector;
        }
        let search_w = if self.search_open || !self.search.is_empty() { 180.0 } else { 40.0 };
        let search_x = inspector_x - 8.0 - search_w;
        if search_w > 40.0 {
            self.search_focused = components::search_capsule(ctx, "search", rect(search_x, y, search_w, 40.0), &mut self.search, tr.tr("Rechercher"), self.focus_search);
            self.focus_search = false;
            if !self.search_focused && self.search.is_empty() {
                self.search_open = false;
            }
        } else {
            self.search_focused = false;
            if components::icon_capsule(ctx, "search-button", rect(search_x, y, 40.0, 40.0), Icon::Search) {
                self.search_open = true;
                self.focus_search = true;
            }
        }
        let pair_x = search_x - 8.0 - 80.0;
        let (split, share) = components::button_pair(ctx, "split-share", rect(pair_x, y, 80.0, 40.0), [Glyph::Split, Glyph::Icon(Icon::Share)]);
        if split {
            self.apply(ctx, Cmd::Split);
        }
        if share {
            let files: Vec<PathBuf> = self.selected.iter().filter(|p| p.is_file()).cloned().collect();
            if !files.is_empty() {
                fs::share(&files);
            }
        }
        let seg_w = 168.0;
        let seg_x = pair_x - 8.0 - seg_w;
        components::segmented_capsule(ctx, "view", rect(seg_x, y, seg_w, 40.0), &mut self.view, &["@grid", "@list", "@columns", "@gallery"]);
        let mut paths: Vec<PathBuf> = Vec::new();
        let mut segments: Vec<String> = Vec::new();
        if fs::is_virtual(&self.cwd) || self.cwd == fs::trash_files_dir() {
            let label = self.places.iter().find(|p| p.path == self.cwd).map(|p| tr.tr(&p.label).to_string()).unwrap_or_default();
            paths.push(self.cwd.clone());
            segments.push(label);
        } else {
            let home = fs::home();
            let (mut acc, rest) = match self.cwd.strip_prefix(&home) {
                Ok(rest) => (home.clone(), rest.to_path_buf()),
                Err(_) => (PathBuf::from("/"), self.cwd.strip_prefix("/").unwrap_or(&self.cwd).to_path_buf()),
            };
            paths.push(acc.clone());
            segments.push(if acc == home { tr.tr("Dossier personnel").to_string() } else { "/".to_string() });
            for part in rest.components() {
                acc.push(part);
                paths.push(acc.clone());
                segments.push(part.as_os_str().to_string_lossy().to_string());
            }
        }
        let crumb = rect(left + 100.0, y, (seg_x - left - 108.0).max(60.0), 40.0);
        if let Some(i) = components::breadcrumb_capsule(ctx, "crumbs", crumb, &segments) {
            self.navigate(paths[i].clone());
        }
    }
}

impl App for Finder {
    fn setup(&mut self, ctx: &mut Context) {
        self.waker = ctx.waker();
        self.thumbs = Some(Thumbs::new(ctx.waker()));
        let watcher = ThemeWatcher::start(ctx.waker());
        self.dark = watcher.dark();
        self.icons = IconTheme::load(self.dark);
        theme::apply(ctx, self.dark);
        self.watcher = Some(watcher);
    }

    fn window_created(&mut self, window: &winit::window::Window) {
        window.set_decorations(false);
    }

    fn file_dropped(&mut self, ctx: &mut Context, path: &std::path::Path) {
        if !fs::is_virtual(&self.cwd) {
            let cwd = self.cwd.clone();
            self.transfer(vec![path.to_path_buf()], cwd, false);
            ctx.request_repaint();
        }
    }

    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        self.refresh_places();
        ctx.request_repaint_after(std::time::Duration::from_secs(3));
        if let Some(t) = self.thumbs.as_mut() {
            t.pump(ctx);
        }
        self.pump_scan();
        self.pump_jobs();
        if let Some(w) = &self.watcher {
            let d = w.dark();
            if d != self.dark {
                self.dark = d;
                theme::apply(ctx, d);
                if let Some(t) = self.icons.as_mut() {
                    t.clear(ctx);
                }
                self.icons = IconTheme::load(d);
            }
        }
        let pal = palette(self.dark);
        chrome::background(ctx, &pal);
        let mut f = chrome::frame(ctx.screen);
        if !self.sidebar_visible {
            f.content.min.x = INSET;
        }
        if self.inspector {
            f.content.max.x -= INSPECTOR_WIDTH;
        }
        let pane_area = self.pane.is_some().then(|| {
            let half = (f.content.width() * 0.45).round();
            let area = Rect { min: vec2(f.content.max.x - half, 0.0), max: vec2(f.content.max.x, f.screen.max.y) };
            f.content.max.x -= half;
            area
        });
        self.shortcuts(ctx);
        if self.view != self.last_view {
            self.last_view = self.view;
            self.rebuild_columns();
        }
        if self.view == 2 {
            self.columns_page(ctx, f, &pal);
        } else if self.view == 3 {
            self.gallery_page(ctx, f, &pal);
        } else {
            self.page(ctx, f, &pal);
        }
        self.inspector_panel(ctx, f, &pal);
        self.bottom_bars(ctx, f, &pal);
        self.tab_bar(ctx, f, &pal);
        self.header(ctx, f, &pal);
        if self.sidebar_visible {
            self.sidebar(ctx, f);
        }
        self.toolbar(ctx, f);
        self.rename_dialog(ctx);
        self.quick_look(ctx, &pal);
        self.confirm_dialog(ctx);
        self.goto_dialog(ctx);
        self.info_dialog(ctx);
        if let Some(area) = pane_area {
            self.second_pane(ctx, area, &pal);
        }
        self.launcher_ui(ctx, &pal);
        self.conflict_dialog(ctx);
        self.delete_dialog(ctx);
        self.drag_badge(ctx);
        self.job_panels(ctx, f);
        self.persist_settings();
    }
}
