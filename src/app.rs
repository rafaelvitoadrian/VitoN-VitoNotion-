use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Duration, Instant},
};

use anyhow::Result;
use eframe::egui::{
    self, Align, Color32, Context, FontFamily, FontId, Frame, Id, Key, Layout, Margin, RichText,
    Stroke, TextStyle, TextureHandle, Ui, Vec2,
};
use uuid::Uuid;

use crate::{
    backup,
    model::{Block, BlockKind, Page, Picture, Workspace},
    store::WorkspaceStore,
};

const PAPER: Color32 = Color32::from_rgb(247, 245, 239);
const CARD: Color32 = Color32::from_rgb(255, 254, 250);
const INK: Color32 = Color32::from_rgb(31, 48, 39);
const MUTED: Color32 = Color32::from_rgb(85, 103, 92);
const LINE: Color32 = Color32::from_rgb(222, 226, 214);
const FOREST: Color32 = Color32::from_rgb(29, 51, 44);
const TEAL: Color32 = Color32::from_rgb(35, 107, 86);
const MINT: Color32 = Color32::from_rgb(218, 238, 225);
const PALE: Color32 = Color32::from_rgb(175, 202, 187);
const SAVE_DELAY: Duration = Duration::from_millis(450);

pub fn configure(ctx: &Context) {
    let mut style = egui::Style {
        visuals: egui::Visuals::light(),
        ..Default::default()
    };
    style.visuals.panel_fill = PAPER;
    style.visuals.window_fill = CARD;
    style.visuals.faint_bg_color = Color32::TRANSPARENT;
    style.visuals.extreme_bg_color = CARD;
    style.visuals.selection.bg_fill = MINT;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, TEAL);
    style.visuals.override_text_color = Some(INK);
    style.spacing.item_spacing = egui::vec2(9.0, 9.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.0));
    ctx.set_style(style);
}

#[derive(Clone, Copy)]
struct DragBlock(Uuid);

enum BlockAction {
    Shift(usize, isize),
    Drop(Uuid, usize, bool),
    Delete(usize),
}

enum Pending {
    DeletePage(Uuid),
    Restore(Workspace),
    DiscardUnsaved,
}

pub struct Editor {
    store: Box<dyn WorkspaceStore>,
    workspace: Workspace,
    revision: i64,
    active: Option<Uuid>,
    path: PathBuf,
    filter: String,
    dirty_since: Option<Instant>,
    save_failed: bool,
    notice: Option<(bool, String)>,
    pending: Option<Pending>,
    textures: HashMap<Uuid, TextureHandle>,
    focus: Option<Uuid>,
    add_open: bool,
    demo: bool,
    discard_on_close: bool,
}

impl Editor {
    pub fn new(
        store: Box<dyn WorkspaceStore>,
        mut workspace: Workspace,
        revision: i64,
        path: PathBuf,
        demo: bool,
    ) -> Self {
        if demo {
            workspace = demo_workspace();
        }
        let active = workspace.pages.first().map(|page| page.id);
        Self {
            store,
            workspace,
            revision,
            active,
            path,
            filter: String::new(),
            dirty_since: None,
            save_failed: false,
            notice: None,
            pending: None,
            textures: HashMap::new(),
            focus: None,
            add_open: false,
            demo,
            discard_on_close: false,
        }
    }

    fn active_index(&self) -> Option<usize> {
        self.active
            .and_then(|id| self.workspace.pages.iter().position(|page| page.id == id))
    }

    fn select(&mut self, id: Option<Uuid>) {
        if self.active != id {
            self.active = id;
            self.textures.clear();
            self.add_open = false;
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty_since = Some(Instant::now());
    }

    fn notify(&mut self, result: Result<()>, success: &str) {
        self.notice = Some(match result {
            Ok(()) => (false, success.to_owned()),
            Err(error) => (true, format!("{error:#}")),
        });
    }

    fn save(&mut self) -> bool {
        if self.dirty_since.is_none() {
            return true;
        }
        match self.store.save(&self.workspace, self.revision) {
            Ok(revision) => {
                self.revision = revision;
                self.dirty_since = None;
                if self.save_failed {
                    self.notice = Some((false, "Perubahan berhasil disimpan.".into()));
                }
                self.save_failed = false;
                true
            }
            Err(error) => {
                self.save_failed = true;
                self.notice = Some((true, format!("Gagal menyimpan perubahan. {error:#}")));
                false
            }
        }
    }

    fn new_page(&mut self) {
        let page = Page::new("");
        let id = page.id;
        self.workspace.pages.push(page);
        self.select(Some(id));
        self.focus = Some(id);
        self.filter.clear();
        self.mark_dirty();
    }

    fn sidebar(&mut self, ctx: &Context) {
        egui::SidePanel::left("pages")
            .exact_width(252.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(FOREST)
                    .inner_margin(Margin::symmetric(19, 18)),
            )
            .show(ctx, |ui| {
                ui.visuals_mut().override_text_color = Some(CARD);
                ui.visuals_mut().extreme_bg_color = Color32::from_rgb(42, 68, 59);
                ui.horizontal(|ui| {
                    Frame::new()
                        .fill(MINT)
                        .corner_radius(11)
                        .inner_margin(Margin::symmetric(11, 7))
                        .show(ui, |ui| {
                            ui.label(RichText::new("V").color(FOREST).strong().size(19.0));
                        });
                    ui.vertical(|ui| {
                        ui.label(RichText::new("VitoNotion").size(20.0).strong().color(CARD));
                        ui.label(RichText::new("Ruang kerja pribadi").size(12.0).color(PALE));
                    });
                });
                ui.add_space(22.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 39.0],
                        egui::Button::new(RichText::new("+   Halaman baru").color(FOREST).strong())
                            .fill(MINT)
                            .corner_radius(9),
                    )
                    .clicked()
                {
                    self.new_page();
                }
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text(RichText::new("Cari halaman…").color(PALE))
                        .margin(Margin::symmetric(10, 8))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(14.0);
                ui.label(RichText::new("HALAMAN").size(11.0).strong().color(PALE));
                let query = self.filter.trim().to_lowercase();
                let mut open = None;
                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 39.0).max(60.0))
                    .show(ui, |ui| {
                        for page in self.workspace.pages.iter().filter(|page| {
                            query.is_empty()
                                || page.name().to_lowercase().contains(&query)
                                || page
                                    .blocks
                                    .iter()
                                    .any(|block| block.text.to_lowercase().contains(&query))
                        }) {
                            let selected = self.active == Some(page.id);
                            let button =
                                egui::Button::new(RichText::new(page.name()).color(if selected {
                                    FOREST
                                } else {
                                    CARD
                                }))
                                .min_size(egui::vec2(ui.available_width(), 33.0))
                                .corner_radius(8)
                                .fill(if selected { MINT } else { FOREST })
                                .truncate();
                            if ui.add(button).clicked() {
                                open = Some(page.id);
                            }
                        }
                    });
                if let Some(id) = open {
                    self.select(Some(id));
                }
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(RichText::new("Penyimpanan lokal").color(PALE).size(12.0))
                        .on_hover_text(self.path.display().to_string());
                });
            });
    }

    fn topbar(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("workspace-toolbar")
            .frame(
                Frame::new()
                    .fill(CARD)
                    .inner_margin(Margin::symmetric(22, 11))
                    .stroke(Stroke::new(1.0_f32, LINE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let name = self
                        .active_index()
                        .map_or("Ruang kerja", |index| self.workspace.pages[index].name());
                    ui.add(egui::Label::new(RichText::new(name).strong()).truncate());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Ekspor ZIP").clicked() {
                            self.export();
                        }
                        if ui.button("Impor ZIP").clicked() {
                            self.import();
                        }
                        if self.save_failed {
                            if ui.button("Coba simpan lagi").clicked() {
                                self.save();
                            }
                        } else {
                            let status = if self.dirty_since.is_some() {
                                "Menyimpan…"
                            } else {
                                "Tersimpan"
                            };
                            ui.label(RichText::new(status).color(TEAL).size(12.0));
                        }
                    });
                });
            });
    }

    fn export(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Cadangan VitoNotion", &["zip"])
            .set_file_name("vitonotion-backup.zip")
            .save_file()
        {
            let path = if path.extension().is_none() {
                path.with_extension("zip")
            } else {
                path
            };
            self.notify(
                backup::export(&path, &self.workspace),
                "Cadangan ZIP tersimpan.",
            );
        }
    }

    fn import(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Cadangan VitoNotion", &["zip"])
            .pick_file()
        {
            match backup::import(&path) {
                Ok(workspace) => self.pending = Some(Pending::Restore(workspace)),
                Err(error) => self.notify(Err(error), ""),
            }
        }
    }

    fn document(&mut self, ui: &mut Ui, index: usize) {
        let outer = ui.available_width();
        let width = (outer - 68.0).clamp(320.0, 790.0);
        ui.horizontal(|ui| {
            ui.add_space(((outer - width) / 2.0 - ui.spacing().item_spacing.x).max(8.0));
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.add_space(25.0);
                let page = &mut self.workspace.pages[index];
                let id = page.id;
                if let Some(picture) = &page.cover {
                    show_picture(ui, &mut self.textures, id, picture, width, 170.0);
                } else {
                    draw_banner(ui, width);
                }
                ui.add_space(4.0);
                let mut changed = false;
                ui.horizontal(|ui| {
                    if ui
                        .small_button(if page.cover.is_some() {
                            "Ganti sampul"
                        } else {
                            "Tambah sampul"
                        })
                        .clicked()
                        && let Some(result) = pick_picture()
                    {
                        match result {
                            Ok(picture) => {
                                page.cover = Some(picture);
                                self.textures.remove(&id);
                                changed = true;
                            }
                            Err(error) => self.notice = Some((true, format!("{error:#}"))),
                        }
                    }
                    if page.cover.is_some() && ui.small_button("Hapus sampul").clicked() {
                        page.cover = None;
                        self.textures.remove(&id);
                        changed = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Hapus halaman").clicked() {
                            self.pending = Some(Pending::DeletePage(id));
                        }
                    });
                });
                let title = ui.add(
                    egui::TextEdit::singleline(&mut page.title)
                        .id(Id::new(("title", id)))
                        .font(FontId::proportional(38.0))
                        .frame(false)
                        .hint_text("Tanpa judul")
                        .desired_width(width),
                );
                changed |= title.changed();
                if self.focus == Some(id) {
                    title.request_focus();
                    self.focus = None;
                }
                ui.add_space(3.0);
                ui.separator();
                ui.add_space(3.0);
                let mut action = None;
                let mut last = None;
                let mut insert = None;
                let mut number = 0;
                let block_count = page.blocks.len();
                for (position, block) in page.blocks.iter_mut().enumerate() {
                    number = if block.kind == BlockKind::Numbered {
                        number + 1
                    } else {
                        0
                    };
                    let mut block_editor = BlockEditor {
                        number,
                        position,
                        count: block_count,
                        textures: &mut self.textures,
                        focus: &mut self.focus,
                        notice: &mut self.notice,
                        action: &mut action,
                        insert: &mut insert,
                    };
                    let (updated, rect) = block_editor.show(ui, block);
                    changed |= updated;
                    last = Some(rect);
                }
                if let Some(action) = action {
                    changed |= apply_action(page, action, &mut self.textures);
                }
                if let Some(position) = insert {
                    let block = Block::new(BlockKind::Text, "");
                    self.focus = Some(block.id);
                    page.blocks
                        .insert((position + 1).min(page.blocks.len()), block);
                    changed = true;
                }
                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new("+  Tambah blok").strong().color(TEAL))
                            .fill(MINT)
                            .corner_radius(8),
                    )
                    .on_hover_text("Ctrl+/ untuk membuka pilihan blok")
                    .clicked()
                {
                    self.add_open = !self.add_open;
                }
                if self.add_open {
                    let mut new_kind = None;
                    ui.horizontal_wrapped(|ui| {
                        for kind in BlockKind::ALL {
                            if ui.button(kind.to_string()).clicked() {
                                new_kind = Some(kind);
                            }
                        }
                    });
                    if let Some(kind) = new_kind {
                        let block = Block::new(kind, "");
                        self.focus = Some(block.id);
                        page.blocks.push(block);
                        self.add_open = false;
                        changed = true;
                    }
                }
                if let Some(rect) = last
                    && self.focus.is_some()
                {
                    ui.scroll_to_rect(rect, Some(Align::Center));
                }
                ui.add_space(31.0);
                if changed {
                    self.mark_dirty();
                }
            });
        });
    }

    fn confirm(&mut self, ctx: &Context) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        let mut decision = None;
        egui::Modal::new(Id::new("confirm")).show(ctx, |ui| {
            ui.set_max_width(390.0);
            match &pending {
                Pending::DeletePage(_) => {
                    ui.heading("Hapus halaman?");
                    ui.label("Halaman dan seluruh blok di dalamnya akan dihapus.");
                    ui.horizontal(|ui| {
                        if ui.button("Batal").clicked() { decision = Some(0); }
                        if ui.button("Hapus").clicked() { decision = Some(1); }
                    });
                }
                Pending::DiscardUnsaved => {
                    ui.heading("Tutup dengan perubahan belum tersimpan?");
                    ui.label("Kembali ke editor untuk mengekspor perubahan ke ZIP, atau tutup dan buang perubahan yang belum tersimpan.");
                    ui.horizontal(|ui| {
                        if ui.button("Kembali ke editor").clicked() { decision = Some(0); }
                        if ui.button("Buang dan tutup").clicked() { decision = Some(1); }
                    });
                }
                Pending::Restore(workspace) => {
                    ui.heading("Pulihkan dari cadangan");
                    ui.label(format!("Cadangan berisi {} halaman. Anda bisa menambahkannya ke ruang kerja atau mengganti seluruh isi saat ini.", workspace.pages.len()));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Batal").clicked() { decision = Some(0); }
                        if ui.button("Tambahkan").clicked() { decision = Some(1); }
                        if ui.button("Ganti seluruh isi").clicked() { decision = Some(2); }
                    });
                }
            }
        });
        match (decision, pending) {
            (None, pending) => self.pending = Some(pending),
            (Some(1), Pending::DeletePage(id)) => {
                self.workspace.pages.retain(|page| page.id != id);
                self.select(self.workspace.pages.first().map(|page| page.id));
                self.mark_dirty();
            }
            (Some(1), Pending::DiscardUnsaved) => {
                self.discard_on_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            (Some(choice @ (1 | 2)), Pending::Restore(imported)) => {
                self.restore(imported, choice == 2)
            }
            _ => {}
        }
    }

    fn restore(&mut self, mut imported: Workspace, replace: bool) {
        let workspace = if replace {
            imported
        } else {
            let mut workspace = self.workspace.clone();
            let mut ids: HashSet<_> = workspace
                .pages
                .iter()
                .flat_map(|page| {
                    std::iter::once(page.id).chain(page.blocks.iter().map(|block| block.id))
                })
                .collect();
            for page in &mut imported.pages {
                while !ids.insert(page.id) {
                    page.id = Uuid::new_v4();
                }
                for block in &mut page.blocks {
                    while !ids.insert(block.id) {
                        block.id = Uuid::new_v4();
                    }
                }
            }
            workspace.pages.append(&mut imported.pages);
            workspace
        };
        match self.store.save(&workspace, self.revision) {
            Ok(revision) => {
                self.workspace = workspace;
                self.revision = revision;
                self.dirty_since = None;
                self.save_failed = false;
                self.select(self.workspace.pages.first().map(|page| page.id));
                self.textures.clear();
                self.notify(Ok(()), "Cadangan telah diimpor.");
            }
            Err(error) => self.notify(Err(error.context("Gagal mengimpor cadangan")), ""),
        }
    }
}

impl eframe::App for Editor {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if !self.save_failed
            && self
                .dirty_since
                .is_some_and(|changed| changed.elapsed() >= SAVE_DELAY)
        {
            self.save();
        }
        if ctx.input(|input| input.viewport().close_requested())
            && !self.discard_on_close
            && !self.save()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(Pending::DiscardUnsaved);
        }
        if self.pending.is_none() {
            if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, Key::S)) {
                self.save();
            }
            if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, Key::Slash)) {
                self.add_open = !self.add_open;
            }
        }
        self.sidebar(ctx);
        self.topbar(ctx);
        if self.demo || self.notice.is_some() {
            egui::TopBottomPanel::bottom("notice")
                .frame(
                    Frame::new()
                        .fill(CARD)
                        .inner_margin(Margin::symmetric(18, 8)),
                )
                .show(ctx, |ui| {
                    if let Some((error, message)) = &self.notice {
                        let close = ui
                            .horizontal_wrapped(|ui| {
                                ui.label(RichText::new(message).color(if *error {
                                    Color32::from_rgb(152, 46, 45)
                                } else {
                                    TEAL
                                }));
                                ui.small_button("Tutup").clicked()
                            })
                            .inner;
                        if close {
                            self.notice = None;
                        }
                    } else {
                        ui.label(RichText::new("Contoh ruang kerja").color(MUTED).size(12.0));
                    }
                });
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(index) = self.active_index() {
                egui::ScrollArea::vertical()
                    .id_salt(self.active)
                    .show(ui, |ui| self.document(ui, index));
            } else {
                ui.vertical_centered(|ui| {
                    ui.add_space(96.0);
                    ui.label(RichText::new("Mulai menulis").size(36.0).strong());
                    ui.label(
                        RichText::new("Buat halaman pertama atau pulihkan ruang kerja dari ZIP.")
                            .color(MUTED),
                    );
                    ui.add_space(10.0);
                    if ui.button("Buat halaman").clicked() {
                        self.new_page();
                    }
                });
            }
        });
        self.confirm(ctx);
        if let Some(changed) = self.dirty_since
            && !self.save_failed
        {
            ctx.request_repaint_after(SAVE_DELAY.saturating_sub(changed.elapsed()));
        }
    }
}

struct BlockEditor<'a> {
    position: usize,
    number: usize,
    count: usize,
    textures: &'a mut HashMap<Uuid, TextureHandle>,
    focus: &'a mut Option<Uuid>,
    notice: &'a mut Option<(bool, String)>,
    action: &'a mut Option<BlockAction>,
    insert: &'a mut Option<usize>,
}

impl BlockEditor<'_> {
    fn show(&mut self, ui: &mut Ui, block: &mut Block) -> (bool, egui::Rect) {
        let mut changed = false;
        let fill = match block.kind {
            BlockKind::Callout => MINT,
            BlockKind::Quote | BlockKind::Code => Color32::from_rgb(236, 239, 230),
            _ => CARD,
        };
        let card = Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, LINE))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (grip, drag) =
                        ui.allocate_exact_size(egui::vec2(16.0, 19.0), egui::Sense::drag());
                    for y in [-4.0, 0.0, 4.0] {
                        for x in [-2.0, 2.0] {
                            ui.painter().circle_filled(
                                grip.center() + egui::vec2(x, y),
                                1.15,
                                MUTED,
                            );
                        }
                    }
                    let drag = drag.on_hover_text("Tarik untuk memindah blok");
                    drag.dnd_set_drag_payload(DragBlock(block.id));
                    ui.menu_button(
                        RichText::new(block.kind.to_string()).color(TEAL).size(12.0),
                        |ui| {
                            for kind in BlockKind::ALL {
                                if ui
                                    .selectable_label(block.kind == kind, kind.to_string())
                                    .clicked()
                                {
                                    if kind != block.kind {
                                        block.kind = kind;
                                        if kind != BlockKind::Image {
                                            block.image = None;
                                            self.textures.remove(&block.id);
                                        }
                                        changed = true;
                                    }
                                    ui.close();
                                }
                            }
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Hapus blok").clicked() {
                            *self.action = Some(BlockAction::Delete(self.position));
                        }
                        if ui
                            .add_enabled(
                                self.position + 1 < self.count,
                                egui::Button::new("Turun").small(),
                            )
                            .on_hover_text("Turunkan blok")
                            .clicked()
                        {
                            *self.action = Some(BlockAction::Shift(self.position, 1));
                        }
                        if ui
                            .add_enabled(self.position > 0, egui::Button::new("Naik").small())
                            .on_hover_text("Naikkan blok")
                            .clicked()
                        {
                            *self.action = Some(BlockAction::Shift(self.position, -1));
                        }
                    });
                });
                if block.kind == BlockKind::Divider {
                    ui.separator();
                    return;
                }
                if block.kind == BlockKind::Image {
                    if let Some(picture) = &block.image {
                        show_picture(
                            ui,
                            self.textures,
                            block.id,
                            picture,
                            ui.available_width(),
                            320.0,
                        );
                    }
                    if ui
                        .small_button(if block.image.is_some() {
                            "Ganti gambar"
                        } else {
                            "Pilih gambar"
                        })
                        .clicked()
                        && let Some(result) = pick_picture()
                    {
                        match result {
                            Ok(picture) => {
                                block.image = Some(picture);
                                self.textures.remove(&block.id);
                                changed = true;
                            }
                            Err(error) => *self.notice = Some((true, format!("{error:#}"))),
                        }
                    }
                }
                ui.horizontal(|ui| {
                    if block.kind == BlockKind::Todo {
                        changed |= ui.checkbox(&mut block.checked, "").changed();
                    } else if block.kind == BlockKind::Bullet {
                        ui.label("•");
                    } else if block.kind == BlockKind::Numbered {
                        ui.label(format!("{}.", self.number));
                    } else if block.kind == BlockKind::Toggle {
                        let title = if block.checked { "Tampilkan" } else { "Lipat" };
                        if ui.small_button(title).clicked() {
                            block.checked = !block.checked;
                            changed = true;
                        }
                        if block.checked {
                            return;
                        }
                    }
                    let font = match block.kind {
                        BlockKind::Heading1 => FontId::proportional(29.0),
                        BlockKind::Heading2 => FontId::proportional(23.0),
                        BlockKind::Heading3 => FontId::proportional(19.0),
                        BlockKind::Code => FontId::new(14.0, FontFamily::Monospace),
                        _ => FontId::proportional(15.0),
                    };
                    let response = ui.add(
                        egui::TextEdit::multiline(&mut block.text)
                            .id(Id::new(("block", block.id)))
                            .desired_rows(1)
                            .desired_width(f32::INFINITY)
                            .frame(false)
                            .hint_text(if block.kind == BlockKind::Image {
                                "Keterangan gambar"
                            } else {
                                "Tulis di sini…"
                            })
                            .font(font),
                    );
                    changed |= response.changed();
                    if *self.focus == Some(block.id) {
                        response.request_focus();
                        *self.focus = None;
                    }
                    if response.has_focus()
                        && ui.input_mut(|input| {
                            input.consume_key(egui::Modifiers::COMMAND, Key::Enter)
                        })
                    {
                        *self.insert = Some(self.position);
                    }
                });
                if block.kind == BlockKind::Link {
                    let url = block.text.trim();
                    if (url.starts_with("https://") || url.starts_with("http://"))
                        && !url.chars().any(char::is_whitespace)
                    {
                        ui.hyperlink_to("Buka di browser", url);
                    }
                }
            })
            .response;
        let drop = ui.interact(card.rect, card.id.with("drop"), egui::Sense::hover());
        if let Some(payload) = drop.dnd_hover_payload::<DragBlock>()
            && payload.0 != block.id
        {
            let after = ui
                .input(|input| input.pointer.interact_pos())
                .is_some_and(|point| point.y > card.rect.center().y);
            let y = if after {
                card.rect.bottom()
            } else {
                card.rect.top()
            };
            ui.painter()
                .hline(card.rect.x_range(), y, Stroke::new(2.0_f32, TEAL));
            if drop.dnd_release_payload::<DragBlock>().is_some() {
                *self.action = Some(BlockAction::Drop(payload.0, self.position, after));
            }
        }
        (changed, card.rect)
    }
}

fn apply_action(
    page: &mut Page,
    action: BlockAction,
    textures: &mut HashMap<Uuid, TextureHandle>,
) -> bool {
    match action {
        BlockAction::Delete(index) => {
            textures.remove(&page.blocks.remove(index).id);
        }
        BlockAction::Shift(index, delta) => {
            let Some(target) = index
                .checked_add_signed(delta)
                .filter(|target| *target < page.blocks.len())
            else {
                return false;
            };
            page.blocks.swap(index, target);
        }
        BlockAction::Drop(id, target, after) => {
            let Some(source) = page.blocks.iter().position(|block| block.id == id) else {
                return false;
            };
            let boundary = target + usize::from(after);
            let destination = boundary - usize::from(source < boundary);
            if source == destination {
                return false;
            }
            let block = page.blocks.remove(source);
            page.blocks.insert(destination, block);
        }
    }
    true
}

fn pick_picture() -> Option<Result<Picture>> {
    rfd::FileDialog::new()
        .add_filter("PNG atau JPEG", &["png", "jpg", "jpeg"])
        .pick_file()
        .map(|path| Picture::read(&path))
}

fn show_picture(
    ui: &mut Ui,
    textures: &mut HashMap<Uuid, TextureHandle>,
    id: Uuid,
    picture: &Picture,
    width: f32,
    height: f32,
) {
    match textures.entry(id) {
        std::collections::hash_map::Entry::Occupied(_) => {}
        std::collections::hash_map::Entry::Vacant(entry) => match picture.decode() {
            Ok(image) => {
                let size = [image.width() as usize, image.height() as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
                entry.insert(ui.ctx().load_texture(
                    id.to_string(),
                    image,
                    egui::TextureOptions::LINEAR,
                ));
            }
            Err(error) => {
                ui.label(format!("Gambar tidak dapat ditampilkan. {error:#}"));
                return;
            }
        },
    }
    if let Some(texture) = textures.get(&id) {
        ui.add(
            egui::Image::new(texture)
                .max_size(Vec2::new(width, height))
                .corner_radius(11),
        );
    }
}

fn draw_banner(ui: &mut Ui, width: f32) {
    use egui::{Pos2, pos2};
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 116.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 13, FOREST);
    let points = |coords: &[(f32, f32)]| -> Vec<Pos2> {
        coords
            .iter()
            .map(|(x, y)| {
                pos2(
                    rect.left() + rect.width() * x,
                    rect.top() + rect.height() * y,
                )
            })
            .collect()
    };
    painter.add(egui::Shape::convex_polygon(
        points(&[(0.10, 0.92), (0.38, 0.36), (0.65, 0.92)]),
        Color32::from_rgb(44, 79, 65),
        Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        points(&[(0.31, 0.92), (0.72, 0.33), (0.89, 0.42), (0.98, 0.92)]),
        Color32::from_rgb(57, 101, 81),
        Stroke::NONE,
    ));
    painter.circle_filled(
        pos2(rect.right() - 95.0, rect.top() + 32.0),
        13.0,
        Color32::from_rgb(224, 189, 130),
    );
    for row in [0.19, 0.28] {
        painter.hline(
            rect.left() + 22.0..=rect.left() + 75.0,
            rect.top() + rect.height() * row,
            Stroke::new(1.0_f32, Color32::from_rgb(108, 150, 127)),
        );
    }
}

fn demo_workspace() -> Workspace {
    let mut first = Page::new("Rencana proyek");
    first.blocks = vec![
        Block::new(
            BlockKind::Text,
            "Satu tempat untuk merangkum arah proyek, pekerjaan minggu ini, dan keputusan yang perlu dicatat.",
        ),
        Block::new(BlockKind::Heading2, "Fokus minggu ini"),
        Block {
            checked: true,
            ..Block::new(BlockKind::Todo, "Susun alur pencatatan dan arsip")
        },
        Block::new(BlockKind::Todo, "Uji cadangan ZIP sebelum pindah perangkat"),
        Block::new(
            BlockKind::Callout,
            "Simpan salinan cadangan setiap selesai memperbarui rencana.",
        ),
    ];
    let mut notes = Page::new("Catatan rapat");
    notes.blocks.push(Block::new(
        BlockKind::Text,
        "Keputusan, pertanyaan terbuka, dan agenda untuk pertemuan berikutnya.",
    ));
    Workspace {
        pages: vec![first, notes, Page::new("Referensi")],
    }
}
