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

const PAPER: Color32 = Color32::from_rgb(253, 253, 250);
const CARD: Color32 = Color32::WHITE;
const SIDEBAR: Color32 = Color32::from_rgb(242, 245, 240);
const INK: Color32 = Color32::from_rgb(35, 43, 38);
const MUTED: Color32 = Color32::from_rgb(90, 105, 97);
const LINE: Color32 = Color32::from_rgb(224, 230, 221);
const TEAL: Color32 = Color32::from_rgb(35, 107, 86);
const MINT: Color32 = Color32::from_rgb(222, 237, 221);
const GUTTER: f32 = 51.0;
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
    style.visuals.widgets.noninteractive.bg_stroke.color = LINE;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, TEAL);
    style.visuals.override_text_color = Some(INK);
    style.visuals.widgets.inactive.weak_bg_fill = SIDEBAR;
    style.visuals.widgets.hovered.weak_bg_fill = MINT;
    style.visuals.widgets.active.weak_bg_fill = MINT;
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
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
            .default_width(224.0)
            .width_range(182.0..=286.0)
            .frame(
                Frame::new()
                    .fill(SIDEBAR)
                    .inner_margin(Margin::symmetric(13, 13)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (mark, _) =
                        ui.allocate_exact_size(egui::vec2(29.0, 29.0), egui::Sense::hover());
                    ui.painter().rect_filled(mark, 8, TEAL);
                    ui.painter().text(
                        mark.center(),
                        egui::Align2::CENTER_CENTER,
                        "V",
                        FontId::proportional(18.0),
                        CARD,
                    );
                    ui.label(RichText::new("VitoNotion").strong().color(INK).size(17.0));
                });
                ui.add_space(8.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text("Cari halaman…")
                        .margin(Margin::symmetric(8, 6))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(10.0);
                ui.label(RichText::new("Halaman").size(12.0).strong().color(MUTED));
                let query = self.filter.trim().to_lowercase();
                let mut open = None;
                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 83.0).max(40.0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for page in self.workspace.pages.iter().filter(|page| {
                            query.is_empty()
                                || page.name().to_lowercase().contains(&query)
                                || page
                                    .blocks
                                    .iter()
                                    .any(|block| block.text.to_lowercase().contains(&query))
                        }) {
                            let selected = self.active == Some(page.id);
                            let (rect, row) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 31.0),
                                egui::Sense::click(),
                            );
                            row.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::SelectableLabel,
                                    true,
                                    selected,
                                    page.name(),
                                )
                            });
                            if selected || row.hovered() || row.has_focus() {
                                ui.painter().rect_filled(rect, 6, MINT);
                            }
                            if selected {
                                let x = rect.left() + 2.0;
                                ui.painter().vline(
                                    x,
                                    rect.top() + 7.0..=rect.bottom() - 7.0,
                                    Stroke::new(2.0_f32, TEAL),
                                );
                            }
                            let icon = egui::Rect::from_center_size(
                                rect.left_center() + egui::vec2(17.0, 0.0),
                                egui::vec2(10.0, 13.0),
                            );
                            ui.painter().rect_stroke(
                                icon,
                                2,
                                Stroke::new(1.0_f32, MUTED),
                                egui::StrokeKind::Inside,
                            );
                            let mut text = egui::text::LayoutJob::simple(
                                page.name().to_owned(),
                                FontId::proportional(14.0),
                                INK,
                                rect.width() - 42.0,
                            );
                            text.wrap.max_rows = 1;
                            text.wrap.break_anywhere = true;
                            let text = ui.painter().layout_job(text);
                            let pos = rect.left_center() + egui::vec2(32.0, -text.size().y / 2.0);
                            ui.painter().galley(pos, text, INK);
                            if row.clicked() {
                                open = Some(page.id);
                            }
                        }
                    });
                if let Some(id) = open {
                    self.select(Some(id));
                }
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(RichText::new("Penyimpanan lokal").color(MUTED).size(12.0))
                        .on_hover_text(self.path.display().to_string());
                    if ui
                        .add(
                            egui::Button::new(RichText::new("+  Halaman baru").color(TEAL))
                                .min_size(egui::vec2(ui.available_width(), 33.0))
                                .frame_when_inactive(false),
                        )
                        .clicked()
                    {
                        self.new_page();
                    }
                    ui.separator();
                });
            });
    }

    fn topbar(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("workspace-toolbar")
            .frame(
                Frame::new()
                    .fill(PAPER)
                    .inner_margin(Margin::symmetric(17, 8)),
            )
            .show(ctx, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.menu_button(RichText::new("Cadangan ZIP").color(TEAL), |ui| {
                        if ui.button("Ekspor ZIP").clicked() {
                            ui.close();
                            self.export();
                        }
                        if ui.button("Impor ZIP").clicked() {
                            ui.close();
                            self.import();
                        }
                    });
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
                        ui.label(RichText::new(status).color(MUTED).size(12.0));
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let name = self
                            .active_index()
                            .map_or("Ruang kerja", |index| self.workspace.pages[index].name());
                        ui.add(egui::Label::new(RichText::new(name).color(MUTED)).truncate());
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
        let width = (outer - 68.0).clamp(300.0, 744.0);
        ui.horizontal(|ui| {
            ui.add_space(((outer - width) / 2.0 - ui.spacing().item_spacing.x).max(8.0));
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.add_space(59.0);
                let page = &mut self.workspace.pages[index];
                let id = page.id;
                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.add_space(GUTTER - ui.spacing().item_spacing.x);
                    ui.vertical(|ui| {
                        let content_width = width - GUTTER;
                        ui.set_width(content_width);
                        if let Some(picture) = &page.cover {
                            show_picture(ui, &mut self.textures, id, picture, content_width, 185.0);
                        }
                        ui.horizontal(|ui| {
                            draw_page_mark(ui);
                            let cover_label = if page.cover.is_some() {
                                "Ganti sampul"
                            } else {
                                "Tambah sampul"
                            };
                            if ui
                                .add(egui::Button::new(cover_label).frame_when_inactive(false))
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
                            ui.menu_button("Opsi halaman", |ui| {
                                if page.cover.is_some() && ui.button("Hapus sampul").clicked() {
                                    page.cover = None;
                                    self.textures.remove(&id);
                                    changed = true;
                                    ui.close();
                                }
                                if ui.button("Hapus halaman").clicked() {
                                    self.pending = Some(Pending::DeletePage(id));
                                    ui.close();
                                }
                            });
                        });
                    });
                });
                ui.horizontal(|ui| {
                    ui.add_space(GUTTER - ui.spacing().item_spacing.x);
                    let title = ui.add(
                        egui::TextEdit::singleline(&mut page.title)
                            .id(Id::new(("title", id)))
                            .font(FontId::proportional(43.0))
                            .margin(Margin::ZERO)
                            .frame(false)
                            .hint_text("Tanpa judul")
                            .desired_width(width - GUTTER),
                    );
                    changed |= title.changed();
                    if self.focus == Some(id) {
                        title.request_focus();
                        self.focus = None;
                    }
                });
                ui.add_space(17.0);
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
                if let Some((position, kind)) = insert {
                    let block = Block::new(kind, "");
                    self.focus = Some(block.id);
                    page.blocks
                        .insert((position + 1).min(page.blocks.len()), block);
                    changed = true;
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(GUTTER - ui.spacing().item_spacing.x);
                    let add = ui
                        .add(
                            egui::Button::new(RichText::new("+  Tambah blok").color(TEAL))
                                .frame_when_inactive(false),
                        )
                        .on_hover_text("Ctrl+/ untuk membuka pilihan blok");
                    let toggle = add.clicked() || std::mem::take(&mut self.add_open);
                    if let Some(kind) = egui::Popup::menu(&add)
                        .open_memory(toggle.then_some(egui::SetOpenCommand::Toggle))
                        .show(|ui| choose_kind(ui, None))
                        .and_then(|result| result.inner)
                    {
                        let block = Block::new(kind, "");
                        self.focus = Some(block.id);
                        page.blocks.push(block);
                        changed = true;
                    }
                });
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
                self.add_open = true;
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
    insert: &'a mut Option<(usize, BlockKind)>,
}

impl BlockEditor<'_> {
    fn show(&mut self, ui: &mut Ui, block: &mut Block) -> (bool, egui::Rect) {
        let mut changed = false;
        let fill = match block.kind {
            BlockKind::Callout => MINT,
            BlockKind::Quote | BlockKind::Code => SIDEBAR,
            _ => Color32::TRANSPARENT,
        };
        let card = ui
            .push_id(block.id, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(GUTTER - 2.0 * ui.spacing().item_spacing.x);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let add = ui
                                .add_sized(
                                    [17.0, 22.0],
                                    egui::Button::new(RichText::new("+").color(MUTED))
                                        .frame_when_inactive(false),
                                )
                                .on_hover_text("Sisipkan blok di bawah");
                            if let Some(kind) = egui::Popup::menu(&add)
                                .show(|ui| choose_kind(ui, None))
                                .and_then(|result| result.inner)
                            {
                                *self.insert = Some((self.position, kind));
                            }
                            let (grip, drag) = ui.allocate_exact_size(
                                egui::vec2(14.0, 22.0),
                                egui::Sense::click_and_drag(),
                            );
                            if drag.hovered() {
                                ui.painter().rect_filled(grip, 4, MINT);
                            }
                            for y in [-4.0, 0.0, 4.0] {
                                for x in [-2.0, 2.0] {
                                    ui.painter().circle_filled(
                                        grip.center() + egui::vec2(x, y),
                                        1.1,
                                        MUTED,
                                    );
                                }
                            }
                            let drag =
                                drag.on_hover_text("Klik untuk opsi blok, tarik untuk memindah");
                            drag.dnd_set_drag_payload(DragBlock(block.id));
                            egui::Popup::menu(&drag).show(|ui| {
                                ui.set_min_width(154.0);
                                if let Some(kind) = ui
                                    .menu_button("Ubah jenis blok", |ui| {
                                        choose_kind(ui, Some(block.kind))
                                    })
                                    .inner
                                    .flatten()
                                    && kind != block.kind
                                {
                                    block.kind = kind;
                                    if kind != BlockKind::Image {
                                        block.image = None;
                                        self.textures.remove(&block.id);
                                    }
                                    changed = true;
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        self.position > 0,
                                        egui::Button::new("Naikkan blok"),
                                    )
                                    .clicked()
                                {
                                    *self.action = Some(BlockAction::Shift(self.position, -1));
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        self.position + 1 < self.count,
                                        egui::Button::new("Turunkan blok"),
                                    )
                                    .clicked()
                                {
                                    *self.action = Some(BlockAction::Shift(self.position, 1));
                                    ui.close();
                                }
                                if ui.button("Hapus blok").clicked() {
                                    *self.action = Some(BlockAction::Delete(self.position));
                                    ui.close();
                                }
                            });
                        });
                    });
                    Frame::new()
                        .fill(fill)
                        .corner_radius(6)
                        .inner_margin(if fill == Color32::TRANSPARENT {
                            Margin::symmetric(0, 2)
                        } else {
                            Margin::symmetric(9, 6)
                        })
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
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
                                        Err(error) => {
                                            *self.notice = Some((true, format!("{error:#}")))
                                        }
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
                                    *self.insert = Some((self.position, BlockKind::Text));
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
                        });
                })
                .response
            })
            .inner;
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

fn choose_kind(ui: &mut Ui, current: Option<BlockKind>) -> Option<BlockKind> {
    ui.set_min_width(154.0);
    for kind in BlockKind::ALL {
        if ui
            .selectable_label(current == Some(kind), kind.to_string())
            .clicked()
        {
            ui.close();
            return Some(kind);
        }
    }
    None
}

fn draw_page_mark(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(46.0, 46.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 12, MINT);
    let stroke = Stroke::new(1.5_f32, TEAL);
    let sheet = egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 23.0));
    painter.rect_stroke(sheet, 3, stroke, egui::StrokeKind::Inside);
    for y in [sheet.top() + 7.0, sheet.top() + 12.0, sheet.top() + 17.0] {
        painter.hline(sheet.left() + 4.0..=sheet.right() - 4.0, y, stroke);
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
