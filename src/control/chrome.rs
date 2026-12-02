//! Custom window chrome shared by the prompt windows.
//!
//! The prompt windows are wide and always on top, so they cover whatever the
//! human is reading while they decide. The native title bar cannot carry Torii
//! buttons, so the windows are undecorated and draw this bar instead: it drags
//! the window, closes it, and collapses it to its own height. Collapsed, the
//! bar keeps the window's primary action within one click, so a prompt can be
//! parked out of the way without losing the ability to answer it. A parked
//! window is also repainted in the folded bar color the human chose, so it can
//! be found again over whatever page it sits on.

use eframe::egui;

use super::theme;

/// Height of the custom title bar, and of the whole window when collapsed.
pub(crate) const TITLE_BAR_HEIGHT: f32 = 30.0;

const BAR_BUTTON_WIDTH: f32 = 26.0;

/// What the human asked of the chrome on this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChromeEvent {
    None,
    Close,
    /// Collapse to the title bar, or restore the full window.
    Toggle,
}

/// Collapse state of a prompt window, and the height to restore it to.
pub(crate) struct WindowState {
    collapsed: bool,
    expanded_height: f32,
    /// A height asked of the window manager, retried until it is accepted.
    pending: Option<f32>,
    /// Set while the pointer that toggled the collapse is still down. The quick
    /// actions appear where the toggle was clicked, and egui hands a widget the
    /// press that started on the widget occupying its slot: without this the
    /// click that collapses the window would also fire the quick action that
    /// takes its place.
    guard: bool,
    /// Whether the window has asked again to stay above the others, once it is
    /// on screen (see [`WindowState::keep_on_top`]).
    on_top: bool,
}

impl WindowState {
    pub(crate) fn new(expanded_height: f32) -> Self {
        Self {
            collapsed: false,
            expanded_height,
            pending: None,
            guard: false,
            on_top: false,
        }
    }

    pub(crate) fn collapsed(&self) -> bool {
        self.collapsed
    }

    /// The height to restore, when the window's own layout changes while it
    /// is collapsed.
    pub(crate) fn set_expanded_height(&mut self, height: f32) {
        self.expanded_height = height;
    }

    /// Whether the quick actions may be shown this frame: not while the click
    /// that toggled the collapse is still being held.
    pub(crate) fn quick_actions_armed(&mut self, ctx: &egui::Context) -> bool {
        if self.guard && !ctx.input(|input| input.pointer.any_down()) {
            self.guard = false;
        }
        !self.guard
    }

    pub(crate) fn toggle(&mut self) {
        self.collapsed = !self.collapsed;
        self.guard = true;
        self.pending = Some(if self.collapsed {
            TITLE_BAR_HEIGHT
        } else {
            self.expanded_height
        });
    }

    /// Restore the full window, when a quick action means the human is coming
    /// back to it.
    pub(crate) fn expand(&mut self) {
        if self.collapsed {
            self.toggle();
        }
    }

    /// Push a pending collapse or restore to the window manager. Returns
    /// whether one was in flight, so a window that also resizes itself for its
    /// own reasons leaves this frame's height alone.
    pub(crate) fn apply(&mut self, ctx: &egui::Context) -> bool {
        self.keep_on_top(ctx);
        let Some(height) = self.pending else {
            return false;
        };
        if set_window_height(ctx, height) {
            self.pending = None;
        }
        true
    }
}

impl WindowState {
    /// Ask again, once the window is on screen, to stay above the others.
    ///
    /// The windows open always on top. eframe maps a window only after its first
    /// frame, and on X11 winit asks for the level before that: the window
    /// manager ignores state requests for an unmapped window, so the request is
    /// lost. From the third pass on the window is mapped, and the request is
    /// repeated there once. Windows applies the level as the window is created,
    /// and there nothing is repeated. Wayland has no request for it at all: there
    /// the desktop helper from `torii desktop install` keeps the window on top.
    fn keep_on_top(&mut self, ctx: &egui::Context) {
        if !cfg!(target_os = "linux") || self.on_top {
            return;
        }
        if ctx.cumulative_pass_nr() < 2 {
            ctx.request_repaint();
            return;
        }
        self.on_top = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::AlwaysOnTop,
        ));
    }
}

/// Resize the window to `height`, keeping its top-left corner where it is.
///
/// Returns whether the resize is done. Before the first frame reports the
/// geometry there is no width to preserve, and on Linux a request is not done
/// until the window shows the new height (see [`RESIZE_NEEDS_CONFIRMATION`]):
/// in both cases the caller retries on the next frame.
pub(crate) fn set_window_height(ctx: &egui::Context, height: f32) -> bool {
    let Some(size) = inner_size(ctx) else {
        return false;
    };
    if resize_confirmed(size.y, height) {
        return true;
    }
    request_inner_size(ctx, egui::vec2(size.x, height));
    !RESIZE_NEEDS_CONFIRMATION
}

/// Whether a resize is only done once the window is seen at the new size.
///
/// On Linux the compositor answers a request with a configure of its own, and
/// one it sent before the request arrived (when the window is activated, say)
/// carries the old size: winit obeys it and the request is lost. So there the
/// request is repeated each frame until the window reports the size. Windows
/// applies the request as it is made, and there it is sent once.
pub(crate) const RESIZE_NEEDS_CONFIRMATION: bool = cfg!(target_os = "linux");

/// Whether the window already has `height`, where a resize must be confirmed.
pub(crate) fn resize_confirmed(current_height: f32, height: f32) -> bool {
    RESIZE_NEEDS_CONFIRMATION && (current_height - height).abs() < 1.0
}

/// The window's current inner size, once the first frame has reported it.
///
/// The viewport's inner rectangle also carries the window's position, which
/// Wayland never tells a client: there it stays unknown for the whole life of
/// the window. The area egui lays out on is the inner size all the same, so
/// it stands in when the rectangle is missing.
pub(crate) fn inner_size(ctx: &egui::Context) -> Option<egui::Vec2> {
    ctx.input(|input| {
        input
            .viewport()
            .inner_rect
            .map(|rect| rect.size())
            .or_else(|| {
                let screen = input.screen_rect();
                (screen.width() > 0.0 && screen.height() > 0.0).then(|| screen.size())
            })
    })
}

/// Ask the window manager for a new inner size.
///
/// The windows are not resizable by the human, and on Linux winit implements
/// that by pinning the minimum and maximum size to the size the window opened
/// with (on X11 and on Wayland alike). The compositor then holds the window to
/// those bounds and a plain resize request does nothing, so the bounds move
/// with the size. Windows keeps a fixed frame without any bounds, and there
/// the request goes out alone.
pub(crate) fn request_inner_size(ctx: &egui::Context, size: egui::Vec2) {
    #[cfg(target_os = "linux")]
    {
        ctx.send_viewport_cmd(egui::ViewportCommand::MaxInnerSize(size));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(size));
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
    ctx.request_repaint();
}

/// Draw the title bar. `quick` renders the window's own quick actions and is
/// only called while collapsed, laid out right to left from the chrome buttons.
///
/// Folded, the window is one bar tall and a tooltip would be clamped back over
/// the very button it describes, blocking the click. So the chrome explains
/// itself only while the window is open, and the quick actions never do: their
/// labels are the same words as the buttons they stand for.
pub(crate) fn title_bar(
    ctx: &egui::Context,
    title: &str,
    collapsed: bool,
    quick_armed: bool,
    quick: impl FnOnce(&mut egui::Ui),
) -> ChromeEvent {
    let mut event = ChromeEvent::None;
    let folded = theme::folded_bar().filter(|_| collapsed);
    let fill = folded.map_or(theme::palette().title_bar_bg, |bar| bar.fill);
    egui::TopBottomPanel::top("torii_title_bar")
        .resizable(false)
        .exact_height(TITLE_BAR_HEIGHT)
        .show_separator_line(true)
        .frame(
            egui::Frame::none()
                .fill(fill)
                .inner_margin(egui::Margin::symmetric(8.0, 0.0)),
        )
        .show(ctx, |ui| {
            if let Some(bar) = folded {
                bar.apply(ui.visuals_mut());
            }
            // Claimed before the buttons so they keep the clicks that land on
            // them: the bar itself only drags where no button sits.
            let bar = ui.interact(
                ui.max_rect(),
                ui.id().with("drag"),
                egui::Sense::click_and_drag(),
            );
            if bar.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if bar.double_clicked() {
                event = ChromeEvent::Toggle;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if close_button(ui, collapsed).clicked() {
                    event = ChromeEvent::Close;
                }
                if fold_button(ui, collapsed).clicked() {
                    event = ChromeEvent::Toggle;
                }
                if collapsed && quick_armed {
                    ui.add_space(6.0);
                    // Stable ids: a quick action must never inherit the press
                    // that landed on the chrome button it replaced.
                    ui.push_id("torii_quick_actions", quick);
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(title).strong())
                            .truncate()
                            .selectable(false),
                    );
                });
            });
        });
    event
}

/// An undecorated window has no frame of its own; outline it so it stays
/// readable over whatever it covers.
pub(crate) fn paint_border(ctx: &egui::Context, collapsed: bool) {
    let color = match theme::folded_bar() {
        Some(bar) if collapsed => bar.border,
        _ => theme::palette().window_border,
    };
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("torii_window_border"),
    ));
    painter.rect_stroke(
        ctx.screen_rect().shrink(0.5),
        0.0,
        egui::Stroke::new(1.0_f32, color),
    );
}

/// The chrome buttons are drawn, not typed: the bundled fonts have no glyph
/// for most window-control symbols and a missing one renders as an empty box.
fn chrome_button(
    ui: &mut egui::Ui,
    id: &str,
    hint: Option<&str>,
) -> (egui::Response, egui::Painter) {
    let mut response = ui
        .push_id(id, |ui| {
            ui.allocate_response(
                egui::vec2(BAR_BUTTON_WIDTH, TITLE_BAR_HEIGHT - 6.0),
                egui::Sense::click(),
            )
        })
        .inner;
    if let Some(hint) = hint {
        response = response.on_hover_text(hint);
    }
    let painter = ui.painter_at(response.rect);
    if response.hovered() {
        painter.rect_filled(
            response.rect,
            3.0,
            ui.visuals().widgets.hovered.weak_bg_fill,
        );
    }
    (response, painter)
}

fn chrome_stroke(ui: &egui::Ui, response: &egui::Response) -> egui::Stroke {
    let color = if response.hovered() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    egui::Stroke::new(1.4_f32, color)
}

fn close_button(ui: &mut egui::Ui, collapsed: bool) -> egui::Response {
    let (response, painter) = chrome_button(ui, "close", (!collapsed).then_some("Fechar"));
    let stroke = chrome_stroke(ui, &response);
    let cross = response.rect.center();
    let arm = 4.5;
    painter.line_segment(
        [
            egui::pos2(cross.x - arm, cross.y - arm),
            egui::pos2(cross.x + arm, cross.y + arm),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(cross.x - arm, cross.y + arm),
            egui::pos2(cross.x + arm, cross.y - arm),
        ],
        stroke,
    );
    response
}

/// Fold and unfold, not minimize: the window keeps its width and its place, so
/// the icon is a chevron pointing the way the body will move, over the line
/// that stands for the title bar it folds into.
fn fold_button(ui: &mut egui::Ui, collapsed: bool) -> egui::Response {
    let hint =
        (!collapsed).then_some("Dobrar a janela até esta barra, mantendo a largura e a posição");
    let (response, painter) = chrome_button(ui, "fold", hint);
    let stroke = chrome_stroke(ui, &response);
    let center = response.rect.center();
    let half = 5.0;
    let rise = 3.0;
    let gap = 4.0;
    // The line stands for this title bar, always above: the chevron points up
    // into it to fold, and down out of it to unfold.
    let line_y = center.y - gap - rise;
    painter.line_segment(
        [
            egui::pos2(center.x - half, line_y),
            egui::pos2(center.x + half, line_y),
        ],
        stroke,
    );
    let tip_y = if collapsed {
        center.y + rise
    } else {
        center.y - rise
    };
    let base_y = if collapsed {
        center.y - rise
    } else {
        center.y + rise
    };
    painter.line_segment(
        [
            egui::pos2(center.x - half, base_y),
            egui::pos2(center.x, tip_y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x, tip_y),
            egui::pos2(center.x + half, base_y),
        ],
        stroke,
    );
    response
}
